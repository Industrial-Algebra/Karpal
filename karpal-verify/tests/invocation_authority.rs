// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(all(feature = "std", unix))]

mod common;

// Observational exceptions — what a deadline execution can and cannot show.
// The production deadline precedence is unchanged. The exit status is not
// observable through the runner in four distinct cases:
//
// 1. Termination mid-hold: at the deadline the runner kills the child in the
//    main wait loop (`src/runner.rs:2078-2095` for an exit observed after the
//    deadline, `2100-2118` for a still-running child) or kills a sleeping
//    version probe (`src/runner.rs:4247-4265`), so a script stopped mid-hold
//    has no observable post-hold exit status through the runner;
//    `deadline_failure` reports `exit_code: None`.
// 2. Late observation: a process that exits on its own inside the last polling
//    interval before the deadline is observed after `Instant::now() >=
//    deadline_at` in the same wait loop (`src/runner.rs:2076-2096`, poll step
//    `2120`) and is reported as a deadline failure with `exit_code: None`
//    without propagating the status it exited with.
// 3. Pipe expiry: when the main script exits while a descendant keeps the
//    pipes open until the deadline, `stdout_capture.wait` and
//    `stderr_capture.wait` (`src/runner.rs:2144-2145`) expire and the branch at
//    `src/runner.rs:2146-2161` returns a deadline failure with `exit_code:
//    None`, so the main script's exit status is not observable through the
//    runner.
// 4. Discarded probe streams: `probe_backend_version` spawns probes with
//    stderr `Stdio::null()` (`src/runner.rs:4238`); on expiry it discards the
//    captured stdout (`src/runner.rs:4250-4263`, `4274-4276`). Probe stderr is
//    never retained, and stdout produced before a sleeping hold is lost on
//    expiry. A successful probe's output is trimmed to its first non-empty
//    line (`src/runner.rs:4277-4282`), and the version fixture
//    `the_version_probe_cannot_change_the_executed_bytes` checks the retained
//    text rather than raw probe bytes.
//
// R14 serial measurements (eight runs per site under their stated
// conditions, not guarantees): immediate pre-hold newline, space and stderr
// mutations were detected 8/8 at every main-process timeout site and 0/8 at
// both sleeping-probe sites (discarded probe streams, phenomenon 4);
// immediate pre-hold exit 43 was reported as Some(43) 8/8 at every
// non-probe timeout site (the two probe sites cannot report the probe's exit
// status as the runner result's exit code). Phenomenon 2 applies to every
// budget: a process that exits inside the last polling margin before any
// deadline is reported as a deadline failure with `exit_code: None`. With
// marker creation delayed (`delay.sh`), the 600 ms checker site detected the
// injected marker delay of 490 ms as exit 43, while injected marker delays of
// 500 to 530 ms were not detected and passed as a deadline failure. These are
// injected marker delays, not measured exit timestamps: per `timing.sh` the
// checker has not even spawned until about 50 ms into the budget, before its
// additional delay. The final polling interval is relative to the last actual
// poll: the main wait loop checks `try_wait` and then sleeps
// `remaining.min(100 ms)` (`src/runner.rs:2120`), so an exit during that final
// sleep after the last actual poll is only observed on the next `try_wait`
// after the deadline. The 600 ms budget is a measured improvement, not a
// guarantee. Full evidence: docs/plans/audit-0.10-karpal-verify-u39.md
// ("Observational exceptions") and target/gates/u39-16-logs/FINDINGS.md.

use std::{
    ffi::{OsStr, OsString},
    fs,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::{PermissionsExt, symlink},
    },
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use karpal_verify::{
    ArtifactError, ArtifactLayout, CommandKind, ExecutionStatus, InvocationError, InvocationPlan,
    KaniConfig, LeanConfig, LeanDriver, LocalProcessRunner, Obligation, ObligationBundle, Origin,
    SmtConfig, Sort, SymbolDeclaration, Term, VerificationTier, VerifierRunner,
    dry_run_bundle_artifacts, hash::sha256_hex, write_bundle_artifacts,
};

fn temp_root(label: &str) -> common::fixture::OwnedFixtureDir {
    let base = std::env::temp_dir();
    let base = fs::canonicalize(&base).unwrap_or(base);
    let pid = std::process::id();
    common::fixture::claim_unique("invocation_authority", |id| {
        base.join(format!("karpal-verify-u26-{label}-{pid}-{id}"))
    })
}

#[test]
fn fixture_root_preserves_preexisting_sentinel() {
    if std::env::var_os("KARPAL_FIXTURE_SENTINEL_CHILD").is_some() {
        let label = std::env::var("KARPAL_FIXTURE_SENTINEL_LABEL").expect("sentinel child label");
        let root = temp_root(&label);
        let owned = root.to_path_buf();
        fs::write(root.join("owned-marker"), b"owned").expect("owned marker should write");
        println!("KARPAL_SENTINEL_OWNED_ROOT={}", owned.display());
        drop(root);
        if common::fixture::cleanup_supported() {
            assert!(
                !owned.exists(),
                "owned fixture root should be removed on drop"
            );
        } else {
            assert!(
                owned.is_dir(),
                "unsupported platforms must preserve the claimed root"
            );
        }
        return;
    }
    common::fixture::verify_preexisting_sentinel_survives(
        "fixture_root_preserves_preexisting_sentinel",
        "sentinel",
        "karpal-verify-u26-sentinel-$$-0",
    );
}

#[test]
fn fixture_root_claims_and_cleans_owned_root() {
    let root = temp_root("control");
    let path = root.to_path_buf();
    assert!(path.is_dir(), "owned root should be created");
    let marker = root.marker_path().to_path_buf();
    assert!(marker.is_file(), "ownership marker should exist");
    assert_eq!(
        fs::read_to_string(&marker).expect("ownership marker readable"),
        root.token()
    );
    fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
    drop(root);
    if common::fixture::cleanup_supported() {
        assert!(!path.exists(), "owned root should be removed on drop");
        assert!(
            !marker.exists(),
            "ownership marker should be removed on drop"
        );
    } else {
        assert!(
            path.is_dir(),
            "unsupported platforms must preserve the claimed root"
        );
        assert!(
            marker.is_file(),
            "unsupported platforms must preserve the ownership marker"
        );
    }
}

fn write_executable(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{body}\n")).expect("fixture should be written");
    let mut permissions = fs::metadata(path)
        .expect("fixture metadata should be readable")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("fixture should be executable");
}

fn test_obligation() -> Obligation {
    Obligation::for_property::<karpal_proof::IsAssociative>(
        "law",
        Origin::new("crate", "item"),
        VerificationTier::External,
        Term::eq(Term::app("k", []), Term::int(1)),
    )
    .with_symbol(SymbolDeclaration::constant_defined(
        "k",
        Sort::Int,
        Term::int(1),
    ))
}

fn test_bundle(name: &str) -> ObligationBundle {
    ObligationBundle::new(name, Origin::new("crate", "item")).with(test_obligation())
}

fn path_string(path: &Path) -> String {
    path.to_str().expect("path should be UTF-8").to_string()
}

fn smt_batch(root: &Path, fixture: &Path) -> karpal_verify::ArtifactBatch {
    let bundle = test_bundle("u26");
    write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.join("artifacts")),
        "U26",
        &SmtConfig::new(path_string(fixture)),
        &LeanConfig::default(),
    )
    .expect("artifacts should be written")
}

fn lean_batch(
    root: &Path,
    fixture: &Path,
    driver: LeanDriver,
    module_name: &str,
) -> karpal_verify::ArtifactBatch {
    let bundle = test_bundle("u26");
    let lean = LeanConfig {
        executable: if driver == LeanDriver::LakeEnv {
            "lean".into()
        } else {
            path_string(fixture)
        },
        args: Vec::new(),
        driver,
        lake_executable: path_string(fixture),
        lake_args: Vec::new(),
    };
    write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.join("artifacts")),
        module_name,
        &SmtConfig::new(path_string(fixture)),
        &lean,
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

fn assert_refused_exact(
    result: &karpal_verify::ExecutionResult,
    probe_marker: &Path,
    check_marker: &Path,
    expected_stderr: &str,
) {
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert_eq!(result.stderr, expected_stderr);
    assert!(!probe_marker.exists(), "the probe must not have run");
    assert!(!check_marker.exists(), "the checker must not have run");
}

fn assert_constructor_reason(error: InvocationError, expected_reason: &str) {
    assert_eq!(
        error,
        InvocationError::UnsupportedArguments {
            reason: expected_reason.to_string()
        }
    );
}

#[test]
fn a_probe_created_positional_input_is_refused_before_probe() {
    let root = temp_root("probe-positional");
    let probe_marker = root.join("probe-marker");
    let check_marker = root.join("check-marker");
    let extra_input = root.join("probe-created.smt2");
    let fixture = root.join("tool.sh");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/probe-marker\" || exit $?; touch \"$root/probe-created.smt2\" || exit $?; printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/check-marker\" || exit $?\nprintf 'unsat\\n'\nexit 0";
    write_executable(&fixture, script);
    let batch = smt_batch(&root, &fixture);
    let mut plan = batch.plan(CommandKind::Smt, 0).expect("SMT plan").clone();
    let input = plan.input_files[0].clone();
    let operand = Path::new(&input)
        .file_name()
        .and_then(OsStr::to_str)
        .expect("input file name")
        .to_string();
    plan.args = vec![path_string(&extra_input), operand];
    let result = LocalProcessRunner::new().run(&plan);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "unsupported invocation: SMT accepts only the optional -smt2 flag before the checked input",
    );
    assert!(
        !extra_input.exists(),
        "the probe must not have created the positional input"
    );
}

#[test]
fn lake_env_probes_outside_the_check_tree_and_executes_bound_bytes() {
    let root = temp_root("lake-staging");
    let layout = ArtifactLayout::new(root.join("artifacts"));
    let module_path = layout.lean_dir.join("Lake.lean");
    let lakefile_path = layout.root.join("lakefile.lean");
    let toolchain_path = layout.root.join("lean-toolchain");
    let probe_marker = root.join("probe-marker");
    let check_marker = root.join("check-marker");
    let mutation_marker = root.join("mutation-marker");
    let probe_pwd_log = root.join("probe-pwd");
    let check_pwd_log = root.join("check-pwd");
    let read_module = root.join("read-module");
    let read_lakefile = root.join("read-lakefile");
    let read_toolchain = root.join("read-toolchain");
    let fixture = root.join("lake-tool.sh");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\n\
         fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\n\
         if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then\n\
           pwd > \"$root/probe-pwd\" || fx \"pwd probe\"\n\
           touch \"$root/probe-marker\" || fx \"touch probe-marker\"\n\
           touch \"$root/mutation-marker\" || fx \"touch mutation-marker\"\n\
           printf 'MUTATED' >> \"$root/artifacts/lean/Lake.lean\" || fx \"printf mutation module\"\n\
           printf 'MUTATED' >> \"$root/artifacts/lakefile.lean\" || fx \"printf mutation lakefile\"\n\
           printf 'MUTATED' >> \"$root/artifacts/lean-toolchain\" || fx \"printf mutation toolchain\"\n\
           printf 'fixture 1\\n' || fx \"printf probe version\"\n\
           exit 0\n\
         fi\n\
         pwd > \"$root/check-pwd\" || fx \"pwd check\"\n\
         touch \"$root/check-marker\" || fx \"touch check-marker\"\n\
         cat \"$3\" > \"$root/read-module\" || fx \"cat module\"\n\
         cat lakefile.lean > \"$root/read-lakefile\" || fx \"cat lakefile\"\n\
         cat lean-toolchain > \"$root/read-toolchain\" || fx \"cat toolchain\"\n\
         exit 0";
    write_executable(&fixture, script);
    let lean = LeanConfig {
        executable: "lean".into(),
        args: Vec::new(),
        driver: LeanDriver::LakeEnv,
        lake_executable: path_string(&fixture),
        lake_args: Vec::new(),
    };
    let bundle = test_bundle("u26");
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "Lake",
        &SmtConfig::new(path_string(&fixture)),
        &lean,
    )
    .expect("artifacts should be written");
    let plan = plan_of_kind(&batch, CommandKind::Lean);
    assert_eq!(
        plan.binding.as_ref().expect("bound").driver(),
        Some(LeanDriver::LakeEnv)
    );
    assert_eq!(plan.binding.as_ref().expect("bound").selector(), None);
    assert_eq!(
        plan.working_directory.as_deref(),
        Some(path_string(&layout.root).as_str())
    );
    assert_eq!(plan.args, vec!["env", "lean", "lean/Lake.lean"]);
    assert_eq!(plan.input_files.len(), 3);
    let original_module = fs::read(&module_path).expect("module source");
    let original_lakefile = fs::read(&lakefile_path).expect("lakefile source");
    let original_toolchain = fs::read(&toolchain_path).expect("toolchain source");
    let digests = vec![
        sha256_hex(&original_module),
        sha256_hex(&original_lakefile),
        sha256_hex(&original_toolchain),
    ];
    let binding_digests = plan
        .binding
        .as_ref()
        .expect("bound")
        .input_digests()
        .to_vec();
    assert_eq!(binding_digests, digests);

    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_lean_stdout(&result, "", "lake env bound execution control");
    common::execution::assert_trusted_success(&result, "lake env bound execution control");
    assert_eq!(
        result.status,
        ExecutionStatus::Success,
        "stderr: {}",
        result.stderr
    );
    assert_eq!(result.plan, plan, "the original plan must be retained");
    assert!(probe_marker.exists());
    assert!(check_marker.exists());
    assert!(mutation_marker.exists());
    assert_eq!(
        fs::read(&read_module).expect("read module"),
        original_module
    );
    assert_eq!(
        fs::read(&read_lakefile).expect("read lakefile"),
        original_lakefile
    );
    assert_eq!(
        fs::read(&read_toolchain).expect("read toolchain"),
        original_toolchain
    );
    assert_eq!(
        sha256_hex(&fs::read(&read_module).expect("module")),
        digests[0]
    );
    assert_eq!(
        sha256_hex(&fs::read(&read_lakefile).expect("lakefile")),
        digests[1]
    );
    assert_eq!(
        sha256_hex(&fs::read(&read_toolchain).expect("toolchain")),
        digests[2]
    );
    assert_ne!(
        fs::read(&module_path).expect("mutated module"),
        original_module
    );
    assert_ne!(
        fs::read(&lakefile_path).expect("mutated lakefile"),
        original_lakefile
    );
    assert_ne!(
        fs::read(&toolchain_path).expect("mutated toolchain"),
        original_toolchain
    );
    let probe_pwd = fs::read_to_string(&probe_pwd_log)
        .expect("probe pwd")
        .trim()
        .to_string();
    let check_pwd = fs::read_to_string(&check_pwd_log)
        .expect("check pwd")
        .trim()
        .to_string();
    assert_ne!(
        probe_pwd, check_pwd,
        "probe and check must use distinct roots"
    );
    assert_ne!(check_pwd, path_string(&layout.root));
    assert_ne!(probe_pwd, path_string(&layout.root));
    assert!(
        !Path::new(&check_pwd).exists(),
        "check root must be cleaned"
    );
    assert!(
        !Path::new(&probe_pwd).exists(),
        "probe root must be cleaned"
    );

    // Edited-cwd refusal: the changed cwd no longer describes the original
    // contained project, and is refused before any probe or staging.
    let edited_root = temp_root("lake-edited-cwd");
    let edited_probe = edited_root.join("probe-marker");
    let edited_check = edited_root.join("check-marker");
    let edited_fixture = edited_root.join("lake-tool.sh");
    let edited_script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/probe-marker\" || exit $?\ntouch \"$root/check-marker\" || exit $?\nexit 0";
    write_executable(&edited_fixture, edited_script);
    let batch = lean_batch(&edited_root, &edited_fixture, LeanDriver::LakeEnv, "Edited");
    let mut plan = plan_of_kind(&batch, CommandKind::Lean);
    let elsewhere = edited_root.join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("elsewhere dir");
    plan.working_directory = Some(path_string(&elsewhere));
    plan.args[2] = plan.input_files[0].clone();
    let result = LocalProcessRunner::new().run(&plan);
    assert_refused_exact(
        &result,
        &edited_probe,
        &edited_check,
        "unsupported invocation: relative module must be relative",
    );

    // A relative operand with the same edited cwd still preserves the
    // structural last-input refusal.
    let mut relative_edited = plan_of_kind(&batch, CommandKind::Lean);
    relative_edited.working_directory = Some(path_string(&elsewhere));
    let result = LocalProcessRunner::new().run(&relative_edited);
    assert_refused_exact(
        &result,
        &edited_probe,
        &edited_check,
        "the input is not the last argument",
    );

    // In an isolated TMPDIR the probe observes only its own owned root; the
    // check tree is created strictly after the probe completes.
    let order_root = temp_root("lake-order");
    let order_tmp = order_root.join("tmp");
    fs::create_dir_all(&order_tmp).expect("order tmp");
    let output = run_isolated(
        "lake_order",
        &order_root,
        order_tmp.as_os_str(),
        Some(&order_root),
    );
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(order_root.join("check-marker").exists());
    assert!(
        order_root.join("probe-empty-root-marker").exists(),
        "probe must observe an empty owned root"
    );
    assert_eq!(
        fs::read_to_string(order_root.join("probe-version-marker")).expect("probe version marker"),
        "fixture 1\n"
    );
    assert_eq!(
        fs::read_dir(&order_tmp)
            .expect("order tmp readable")
            .count(),
        0
    );
}

#[test]
fn lean_version_only_bound_plan_cannot_certify() {
    let root = temp_root("lean-version");
    let module = root.join("artifacts").join("lean").join("U26.lean");
    for (config, expected_reason) in [
        (
            LeanConfig::default().with_arg("--version"),
            "Lean Direct accepts no arguments",
        ),
        (
            LeanConfig::default().with_arg("-version"),
            "Lean Direct accepts no arguments",
        ),
        (
            LeanConfig::default()
                .with_driver(LeanDriver::LakeEnv)
                .with_arg("--version"),
            "LakeEnv accepts only env <lean_executable> <relative_module>",
        ),
        (
            LeanConfig::default()
                .with_driver(LeanDriver::LakeEnv)
                .with_lake_arg("-version"),
            "LakeEnv accepts only env <lean_executable> <relative_module>",
        ),
    ] {
        let error = InvocationPlan::lean(&config, &module)
            .expect_err("version-only configuration must be refused");
        assert_constructor_reason(error, expected_reason);
    }

    let probe_marker = root.join("probe-marker");
    let check_marker = root.join("check-marker");
    let fixture = root.join("lean-tool.sh");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/probe-marker\" || exit $?; printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/check-marker\" || exit $?\nexit 0";
    write_executable(&fixture, script);
    let batch = lean_batch(&root, &fixture, LeanDriver::Direct, "U26");
    let plan = plan_of_kind(&batch, CommandKind::Lean);
    let input = plan.input_files[0].clone();
    for flag in ["--version", "-version"] {
        let mut edited = plan.clone();
        edited.args = vec![flag.to_string(), input.clone()];
        let result = LocalProcessRunner::new().run(&edited);
        assert_refused_exact(
            &result,
            &probe_marker,
            &check_marker,
            "unsupported invocation: Lean Direct accepts only the checked input",
        );
        assert!(!result.is_trusted_success());
        let obligation = test_obligation();
        assert!(
            !matches!(result.certificate_for(0, &obligation), Ok(Some(_))),
            "a version-only plan must not certify"
        );
    }
    let mut truncated = plan.clone();
    truncated.args = vec!["--version".into()];
    let result = LocalProcessRunner::new().run(&truncated);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "the input is not the last argument",
    );
    assert!(!probe_marker.exists());
    assert!(!check_marker.exists());
}

#[test]
fn lake_absolute_executable_has_executable_role() {
    let root = temp_root("lake-absolute-exe");
    let probe_marker = root.join("probe-marker");
    let check_marker = root.join("check-marker");
    let fixture = root.join("lake-tool.sh");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/probe-marker\" || exit $?; printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/check-marker\" || exit $?\nexit 0";
    write_executable(&fixture, script);
    let lean = LeanConfig {
        executable: path_string(&fixture),
        args: Vec::new(),
        driver: LeanDriver::LakeEnv,
        lake_executable: path_string(&fixture),
        lake_args: Vec::new(),
    };
    let batch = write_bundle_artifacts(
        &test_bundle("u26"),
        &ArtifactLayout::new(root.join("artifacts")),
        "Absolute",
        &SmtConfig::new(path_string(&fixture)),
        &lean,
    )
    .expect("absolute executable artifacts should be written");
    let plan = plan_of_kind(&batch, CommandKind::Lean);
    assert_eq!(plan.executable, path_string(&fixture));
    assert_eq!(plan.args[1], path_string(&fixture));
    assert_eq!(
        plan.binding.as_ref().expect("bound").driver(),
        Some(LeanDriver::LakeEnv)
    );
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_lean_stdout(&result, "", "lake absolute executable control");
    common::execution::assert_trusted_success(&result, "lake absolute executable control");
    assert_eq!(
        result.status,
        ExecutionStatus::Success,
        "stderr: {}",
        result.stderr
    );
    assert!(probe_marker.exists());
    assert!(check_marker.exists());
    let _ = fs::remove_file(&probe_marker);
    let _ = fs::remove_file(&check_marker);

    // Malformed/missing/extra env, option-shaped/non-Lean/reserved operands,
    // and renamed version flags are all refused before the probe.
    let lean_executable = plan.args[1].clone();
    let relative = plan.args[2].clone();
    let malformed = vec![
        (
            vec!["lean".into(), relative.clone()],
            "unsupported invocation: LakeEnv requires env <lean_executable> <relative_module>",
        ),
        (
            vec!["env".into(), "env".into(), "lean".into(), relative.clone()],
            "unsupported invocation: LakeEnv requires env <lean_executable> <relative_module>",
        ),
        (
            vec!["notenv".into(), lean_executable.clone(), relative.clone()],
            "unsupported invocation: LakeEnv requires env <lean_executable> <relative_module>",
        ),
        (
            vec![
                "env".into(),
                lean_executable.clone(),
                "extra".into(),
                relative.clone(),
            ],
            "unsupported invocation: LakeEnv requires env <lean_executable> <relative_module>",
        ),
        (
            vec!["env".into(), lean_executable.clone(), "-module.lean".into()],
            "unsupported invocation: relative module is option-shaped",
        ),
        (
            vec![
                "env".into(),
                lean_executable.clone(),
                "lean/Module.txt".into(),
            ],
            "unsupported invocation: relative module must end in .lean",
        ),
        (
            vec!["env".into(), lean_executable.clone(), "--version".into()],
            "unsupported invocation: relative module is option-shaped",
        ),
        (
            vec!["env".into(), lean_executable.clone(), "-version".into()],
            "unsupported invocation: relative module is option-shaped",
        ),
        (
            vec![
                "env".into(),
                lean_executable.clone(),
                "lakefile.lean".into(),
            ],
            "unsupported invocation: relative module collides with a reserved project file",
        ),
        (
            vec![
                "env".into(),
                lean_executable.clone(),
                "lakefile.lean/Module.lean".into(),
            ],
            "unsupported invocation: relative module uses a reserved project path component",
        ),
        (
            vec![
                "env".into(),
                lean_executable.clone(),
                "../escape.lean".into(),
            ],
            "unsupported invocation: relative module contains a .. component",
        ),
        (
            vec![
                "env".into(),
                lean_executable.clone(),
                "lean-toolchain/Module.lean".into(),
            ],
            "unsupported invocation: relative module uses a reserved project path component",
        ),
    ];
    let layout_root = PathBuf::from(
        plan.working_directory
            .as_deref()
            .expect("Lake plan has a working directory"),
    );
    for (args, expected_stderr) in malformed {
        let mut edited = plan.clone();
        let final_operand = args.last().expect("operand exists").clone();
        edited.args = args;
        edited.input_files[0] = path_string(&layout_root.join(final_operand));
        let result = LocalProcessRunner::new().run(&edited);
        assert_refused_exact(&result, &probe_marker, &check_marker, expected_stderr);
    }
    // Driver/cardinality mismatch: a LakeEnv binding with a Direct-shaped plan,
    // and a 3→1 input cardinality edit.
    let mut direct_shape = plan.clone();
    direct_shape.args = vec![plan.input_files[0].clone()];
    let result = LocalProcessRunner::new().run(&direct_shape);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "unsupported invocation: LakeEnv requires env <lean_executable> <relative_module>",
    );
    let mut cardinality = plan.clone();
    cardinality.input_files.truncate(1);
    let result = LocalProcessRunner::new().run(&cardinality);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "unsupported invocation: LakeEnv requires module, lakefile and lean-toolchain inputs in order",
    );
    let mut backend_mismatch = plan.clone();
    backend_mismatch.kind = CommandKind::Smt;
    let result = LocalProcessRunner::new().run(&backend_mismatch);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "unsupported invocation: binding backend does not match the plan kind",
    );

    // Preserved structural duplicate/displaced/extra-file diagnostics and the
    // original-dot operand refusal.
    let mut duplicate = plan.clone();
    duplicate.args.insert(2, plan.args[2].clone());
    let result = LocalProcessRunner::new().run(&duplicate);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "ambiguous input: argument 2 also names the checked input",
    );
    let mut displaced = plan.clone();
    displaced.args.push("-version".into());
    let result = LocalProcessRunner::new().run(&displaced);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "the input is not the last argument",
    );
    let mut leading_extra = plan.clone();
    leading_extra.args.insert(0, "lakefile.lean".into());
    let result = LocalProcessRunner::new().run(&leading_extra);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        &format!(
            "unexpected file argument 0: {}",
            layout_root.join("lakefile.lean").display()
        ),
    );
    let mut env_extra = plan.clone();
    env_extra.args.insert(1, "lakefile.lean".into());
    let result = LocalProcessRunner::new().run(&env_extra);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        &format!("unexpected file argument 2: {}", lean_executable),
    );
    let mut extra = plan.clone();
    extra.args.insert(2, "lakefile.lean".into());
    let result = LocalProcessRunner::new().run(&extra);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        &format!(
            "unexpected file argument 2: {}",
            layout_root.join("lakefile.lean").display()
        ),
    );
    let extra_txt_path = layout_root.join("extra.txt");
    fs::write(&extra_txt_path, b"extra").expect("extra.txt should be written");
    let mut extra_txt_index0 = plan.clone();
    extra_txt_index0.args.insert(0, "extra.txt".into());
    let result = LocalProcessRunner::new().run(&extra_txt_index0);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        &format!("unexpected file argument 0: {}", extra_txt_path.display()),
    );
    let mut extra_txt_index2 = plan.clone();
    extra_txt_index2.args.insert(2, "extra.txt".into());
    let result = LocalProcessRunner::new().run(&extra_txt_index2);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        &format!("unexpected file argument 2: {}", extra_txt_path.display()),
    );
    let mut dot_operand = plan.clone();
    dot_operand.args[2] = "lean/./Absolute.lean".into();
    let result = LocalProcessRunner::new().run(&dot_operand);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "unsupported invocation: relative module contains a . component",
    );

    // Extra env/options are refused by construction as typed errors.
    let module = root.join("artifacts").join("lean").join("Absolute.lean");
    for config in [
        LeanConfig::default()
            .with_driver(LeanDriver::LakeEnv)
            .with_lake_arg("env"),
        LeanConfig::default()
            .with_driver(LeanDriver::LakeEnv)
            .with_arg("--version"),
        LeanConfig::default()
            .with_driver(LeanDriver::LakeEnv)
            .with_lake_arg("-version"),
    ] {
        let error = InvocationPlan::lean(&config, &module)
            .expect_err("extra LakeEnv option must be refused");
        assert_constructor_reason(
            error,
            "LakeEnv accepts only env <lean_executable> <relative_module>",
        );
    }
    // Public lean_in_project containment and lexical checks.
    let project = root.join("project");
    let lake_config = LeanConfig::default().with_driver(LeanDriver::LakeEnv);
    for (module, expected_reason) in [
        (
            root.join("outside.lean"),
            "module is not contained under the project root",
        ),
        (
            root.join("project").join("..").join("escape.lean"),
            "module path contains a .. component",
        ),
        (
            root.join("project").join("noext"),
            "relative module must end in .lean",
        ),
        (
            root.join("project").join("-option.lean"),
            "relative module is option-shaped",
        ),
        (
            root.join("project").join("lakefile.lean"),
            "relative module collides with a reserved project file",
        ),
        (
            root.join("project").join("lakefile.lean").join("M.lean"),
            "relative module uses a reserved project path component",
        ),
        (
            root.join("project").join("lean-toolchain").join("M.lean"),
            "relative module uses a reserved project path component",
        ),
        (
            root.join("project").join("lean").join(".").join("Dot.lean"),
            "module path contains a . component",
        ),
    ] {
        let error = InvocationPlan::lean_in_project(&lake_config, &module, &project)
            .expect_err("invalid project module must be refused");
        assert_constructor_reason(error, expected_reason);
    }
    let dot_project = project.join(".");
    let dot_project_error = InvocationPlan::lean_in_project(
        &lake_config,
        project.join("lean").join("Valid.lean"),
        &dot_project,
    )
    .expect_err("project root with a . component must be refused");
    assert_constructor_reason(dot_project_error, "project root contains a . component");
    let bad_module = std::ffi::OsStr::from_bytes(b"p/d/k\xff.lean");
    let non_utf8 = InvocationPlan::lean(&lake_config, Path::new(bad_module))
        .expect_err("non-UTF-8 module path must stay typed NonUtf8Path");
    assert!(
        matches!(
            non_utf8,
            InvocationError::NonUtf8Path { role: "module", .. }
        ),
        "unexpected error: {non_utf8:?}"
    );
    let valid = InvocationPlan::lean_in_project(
        &lake_config,
        project.join("lean").join("Valid.lean"),
        &project,
    )
    .expect("contained module should construct");
    assert_eq!(valid.args, vec!["env", "lean", "lean/Valid.lean"]);
    assert_eq!(
        valid.input_files,
        vec![
            path_string(&project.join("lean").join("Valid.lean")),
            path_string(&project.join("lakefile.lean")),
            path_string(&project.join("lean-toolchain")),
        ]
    );

    // A valid absolute executable named tool.lean must succeed identically to
    // tool: production-role exemption must not reject `.lean` suffixes.
    let tool_case_root = root.join("tool-lean-case");
    fs::create_dir_all(&tool_case_root).expect("tool case root");
    let tool_lake_fixture = tool_case_root.join("lake-tool.sh");
    write_executable(
        &tool_lake_fixture,
        "case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\nexit 0",
    );
    let mut executable_results = Vec::new();
    for name in ["tool.lean", "tool"] {
        let executable_path = tool_case_root.join(name);
        write_executable(&executable_path, "exit 0");
        let lean = LeanConfig {
            executable: path_string(&executable_path),
            args: Vec::new(),
            driver: LeanDriver::LakeEnv,
            lake_executable: path_string(&tool_lake_fixture),
            lake_args: Vec::new(),
        };
        let batch = write_bundle_artifacts(
            &test_bundle("tool_lean"),
            &ArtifactLayout::new(tool_case_root.join(format!("artifacts-{name}"))),
            "ToolLean",
            &SmtConfig::new(path_string(&tool_lake_fixture)),
            &lean,
        )
        .expect("tool executable artifacts should write");
        let plan = plan_of_kind(&batch, CommandKind::Lean);
        assert_eq!(plan.args[1], path_string(&executable_path));
        let result = LocalProcessRunner::new().run(&plan);
        common::execution::assert_lean_stdout(
            &result,
            "",
            &format!("tool case Lean control {name}"),
        );
        common::execution::assert_trusted_success(
            &result,
            &format!("tool case Lean control {name}"),
        );
        assert_eq!(
            result.status,
            ExecutionStatus::Success,
            "executable {name} failed: {}",
            result.stderr
        );
        assert!(result.is_trusted_success());
        executable_results.push((
            result.status,
            result.exit_code,
            result.stdout,
            result.stderr,
            result.backend_version,
        ));
    }
    assert_eq!(
        executable_results[0], executable_results[1],
        "tool.lean and tool must succeed identically"
    );
}

#[test]
fn relative_temp_directory_yields_absolute_snapshot() {
    let root = temp_root("relative-tmp");
    let tmp = root.join("relative-tmp");
    fs::create_dir_all(&tmp).expect("relative tmp dir");
    let output = run_isolated(
        "relative_tmp",
        &root,
        OsStr::new("relative-tmp"),
        Some(&root),
    );
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let recorded = fs::read_to_string(root.join("snapshot-record"))
        .expect("snapshot record")
        .trim()
        .to_string();
    let recorded_path = PathBuf::from(&recorded);
    assert!(
        recorded_path.is_absolute(),
        "snapshot path must be absolute: {recorded}"
    );
    let canonical_tmp = fs::canonicalize(&tmp).expect("canonical relative tmp");
    assert_eq!(recorded_path.parent(), Some(canonical_tmp.as_path()));
    assert!(!recorded_path.exists(), "snapshot must be cleaned");
    assert_eq!(
        fs::read_dir(&tmp).expect("tmp readable").count(),
        0,
        "owned probe/check/snapshot paths must be cleaned"
    );
    let source = fs::read(root.join("artifacts").join("smt").join("0000-law.smt2"))
        .expect("source artifact");
    let read_back = fs::read(root.join("snapshot-content")).expect("snapshot content");
    assert_eq!(source, read_back);

    // Relative TMPDIR that traverses to a sibling directory (`../temp`) is
    // normalized to an owned absolute base independent of cwd.
    let parent_root = temp_root("relative-parent-tmp");
    let parent_tmp = parent_root.join("temp");
    let parent_cwd = parent_root.join("subdir");
    fs::create_dir_all(&parent_tmp).expect("parent temp");
    fs::create_dir_all(&parent_cwd).expect("parent cwd");
    let canonical_parent_tmp = fs::canonicalize(&parent_tmp).expect("canonical parent temp");
    let output = run_isolated(
        "relative_tmp",
        &parent_root,
        OsStr::new("../temp"),
        Some(&parent_cwd),
    );
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let recorded = fs::read_to_string(parent_root.join("snapshot-record"))
        .expect("snapshot record")
        .trim()
        .to_string();
    let recorded_path = PathBuf::from(&recorded);
    assert!(recorded_path.is_absolute());
    assert_eq!(recorded_path.parent(), Some(canonical_parent_tmp.as_path()));
    assert!(!recorded_path.exists());
    assert_eq!(
        fs::read_dir(&parent_tmp)
            .expect("parent tmp readable")
            .count(),
        0
    );
    let parent_source = fs::read(
        parent_root
            .join("artifacts")
            .join("smt")
            .join("0000-law.smt2"),
    )
    .expect("parent source artifact");
    assert_eq!(
        fs::read(parent_root.join("snapshot-content")).expect("parent snapshot content"),
        parent_source
    );

    // A NONEXISTENT NON-UTF-8 TMPDIR whose raw spelling contains `..` still
    // fails the UTF-8 check BEFORE normalization, and creates nothing.
    let traversal_root = temp_root("nonutf-traversal");
    let traversal_tmp = traversal_root.join("relative-tmp");
    fs::create_dir_all(&traversal_tmp).expect("traversal tmp dir");
    let traversal_bad = OsString::from_vec(b"bad-\xff/../relative-tmp".to_vec());
    let output = run_isolated(
        "nonexistent_nonutf_traversal",
        &traversal_root,
        traversal_bad.as_os_str(),
        Some(&traversal_root),
    );
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(traversal_root.join("child-stderr")).expect("child stderr record"),
        "snapshot path is not valid UTF-8"
    );
    assert_eq!(
        fs::read_dir(&traversal_tmp)
            .expect("traversal tmp readable")
            .count(),
        0
    );
    assert!(
        !traversal_root
            .join(OsString::from_vec(b"bad-\xff".to_vec()))
            .exists()
    );

    // Symlink + `..` in TMPDIR must resolve through the filesystem to the
    // canonical target directory, not lexically pop the symlink component.
    let symlink_root = temp_root("symlink-tmp");
    let symlink_target = symlink_root.join("target");
    fs::create_dir_all(symlink_target.join("sub")).expect("symlink sub");
    fs::create_dir_all(symlink_target.join("temp")).expect("symlink temp");
    let link = symlink_root.join("link");
    symlink(symlink_target.join("sub"), &link).expect("symlink should be created");
    let output = run_isolated(
        "relative_tmp",
        &symlink_root,
        OsStr::new("link/../temp"),
        Some(&symlink_root),
    );
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let recorded = fs::read_to_string(symlink_root.join("snapshot-record"))
        .expect("snapshot record")
        .trim()
        .to_string();
    let recorded_path = PathBuf::from(&recorded);
    let canonical_temp = fs::canonicalize(symlink_target.join("temp")).expect("canonical temp");
    assert!(recorded_path.is_absolute());
    assert_eq!(recorded_path.parent(), Some(canonical_temp.as_path()));
    assert!(
        !symlink_root.join("temp").exists(),
        "lexical pop must not create a sibling temp directory"
    );
    assert_eq!(
        fs::read_dir(&canonical_temp)
            .expect("canonical temp readable")
            .count(),
        0
    );
    let symlink_source = fs::read(
        symlink_root
            .join("artifacts")
            .join("smt")
            .join("0000-law.smt2"),
    )
    .expect("symlink source");
    assert_eq!(
        fs::read(symlink_root.join("snapshot-content")).expect("symlink snapshot content"),
        symlink_source
    );

    // A NONEXISTENT NON-UTF-8 TMPDIR: exact string refusal, no marker and no
    // created path.
    let non_existing_root = temp_root("nonutf-missing");
    let bad = non_existing_root.join(OsString::from_vec(b"bad-\xff".to_vec()));
    let output = run_isolated(
        "nonexistent_nonutf",
        &non_existing_root,
        bad.as_os_str(),
        Some(&non_existing_root),
    );
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr =
        fs::read_to_string(non_existing_root.join("child-stderr")).expect("child stderr record");
    assert_eq!(stderr, "snapshot path is not valid UTF-8");
    assert!(!bad.exists(), "no path may be created under a bad TMPDIR");
    assert!(!non_existing_root.join("probe-marker").exists());
    assert!(!non_existing_root.join("check-marker").exists());

    // Existing non-UTF-8 directory control.
    let existing_root = temp_root("nonutf-existing");
    let bad_existing = existing_root.join(OsString::from_vec(b"bad-\xff".to_vec()));
    fs::create_dir_all(&bad_existing).expect("bad existing dir");
    let output = run_isolated(
        "existing_nonutf",
        &existing_root,
        bad_existing.as_os_str(),
        Some(&existing_root),
    );
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr =
        fs::read_to_string(existing_root.join("child-stderr")).expect("child stderr record");
    assert_eq!(stderr, "snapshot path is not valid UTF-8");
    assert_eq!(
        fs::read_dir(&bad_existing)
            .expect("bad dir readable")
            .count(),
        0
    );

    // Valid-but-missing TMPDIR is a distinct I/O failure, not the string
    // snapshot-path refusal.
    let missing_root = temp_root("missing-tmp");
    let missing = missing_root.join("missing-tmp");
    let output = run_isolated(
        "missing_valid",
        &missing_root,
        missing.as_os_str(),
        Some(&missing_root),
    );
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr =
        fs::read_to_string(missing_root.join("child-stderr")).expect("child stderr record");
    assert_ne!(stderr, "snapshot path is not valid UTF-8");
    assert!(
        stderr.contains("No such file or directory"),
        "nonexistent valid TMPDIR must be a distinct OS failure: {stderr}"
    );
    assert!(
        !missing.exists(),
        "the missing directory must not be created"
    );
    assert!(!missing_root.join("probe-marker").exists());
    assert!(!missing_root.join("check-marker").exists());
}

#[test]
fn nested_layout_root_is_used_for_plan_and_execution() {
    let root = temp_root("nested-layout");
    let layout = ArtifactLayout {
        root: root.join("artifacts"),
        smt_dir: root.join("artifacts").join("smt"),
        lean_dir: root.join("artifacts").join("lean").join("nested"),
        kani_dir: root.join("artifacts").join("kani"),
    };
    let check_marker = root.join("check-marker");
    let fixture = root.join("lake-tool.sh");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\n\
         case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\n\
         [ -f lakefile.lean ] || exit 4\n\
         [ -f lean-toolchain ] || exit 5\n\
         [ -f \"$3\" ] || exit 6\n\
         touch \"$root/check-marker\" || exit $?\n\
         exit 0";
    write_executable(&fixture, script);
    let lean = LeanConfig {
        executable: "lean".into(),
        args: Vec::new(),
        driver: LeanDriver::LakeEnv,
        lake_executable: path_string(&fixture),
        lake_args: Vec::new(),
    };
    let bundle = test_bundle("u26");
    let written = write_bundle_artifacts(
        &bundle,
        &layout,
        "Nested",
        &SmtConfig::new(path_string(&fixture)),
        &lean,
    )
    .expect("nested artifacts should be written");
    let lean_plan = plan_of_kind(&written, CommandKind::Lean);
    assert_eq!(
        lean_plan.working_directory.as_deref(),
        Some(path_string(&layout.root).as_str())
    );
    assert_eq!(
        lean_plan.args,
        vec!["env", "lean", "lean/nested/Nested.lean"]
    );
    assert_eq!(
        lean_plan.input_files,
        vec![
            path_string(&layout.lean_dir.join("Nested.lean")),
            path_string(&layout.root.join("lakefile.lean")),
            path_string(&layout.root.join("lean-toolchain")),
        ]
    );
    let binding = lean_plan.binding.as_ref().expect("binding");
    assert_eq!(binding.driver(), Some(LeanDriver::LakeEnv));
    assert_eq!(binding.selector(), None);
    let original_module = fs::read(layout.lean_dir.join("Nested.lean")).expect("module");
    let original_lakefile = fs::read(layout.root.join("lakefile.lean")).expect("lakefile");
    let original_toolchain = fs::read(layout.root.join("lean-toolchain")).expect("toolchain");
    assert_eq!(
        binding.input_digests(),
        [
            sha256_hex(&original_module),
            sha256_hex(&original_lakefile),
            sha256_hex(&original_toolchain),
        ]
    );
    let result = LocalProcessRunner::new().run(&lean_plan);
    common::execution::assert_lean_stdout(&result, "", "nested layout Lean control");
    common::execution::assert_trusted_success(&result, "nested layout Lean control");
    assert_eq!(
        result.status,
        ExecutionStatus::Success,
        "stderr: {}",
        result.stderr
    );
    assert!(check_marker.exists());

    // Dry and written batches preserve the same original plans, bindings and
    // ordered digests for the nested layout.
    let dry = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "Nested",
        &SmtConfig::new(path_string(&fixture)),
        &lean,
    )
    .expect("dry run nested");
    assert_eq!(
        dry, written,
        "same-layout dry and written batches must preserve full plans, records and bindings"
    );
    let dry_lean = plan_of_kind(&dry, CommandKind::Lean);
    assert_eq!(
        dry_lean.binding.as_ref().expect("dry bound").driver(),
        Some(LeanDriver::LakeEnv)
    );
    assert_eq!(
        dry_lean.binding.as_ref().expect("dry bound").selector(),
        None
    );
    assert_eq!(dry_lean.binding, lean_plan.binding);
    assert_eq!(dry_lean.args, lean_plan.args);
    assert_eq!(dry_lean.working_directory, lean_plan.working_directory);
    assert_eq!(dry_lean.input_files, lean_plan.input_files);

    // Absolute unrelated directory, ParentDir escape, and reserved project
    // path conflicts are rejected before any write.
    let outside = temp_root("layout-outside");
    let mut bad = ArtifactLayout::new(root.join("bad-outside"));
    bad.smt_dir = outside.to_path_buf();
    assert!(matches!(
        bad.validate(),
        Err(ArtifactError::InvalidLayout { .. })
    ));
    assert!(matches!(
        dry_run_bundle_artifacts(
            &bundle,
            &bad,
            "Nested",
            &SmtConfig::new(path_string(&fixture)),
            &lean
        ),
        Err(ArtifactError::InvalidLayout { .. })
    ));
    assert!(matches!(
        write_bundle_artifacts(
            &bundle,
            &bad,
            "Nested",
            &SmtConfig::new(path_string(&fixture)),
            &lean
        ),
        Err(ArtifactError::InvalidLayout { .. })
    ));
    assert!(!root.join("bad-outside").exists());

    let mut parent_escape = ArtifactLayout::new(root.join("bad-parent"));
    parent_escape.lean_dir = parent_escape.root.join("..").join("outside");
    assert!(matches!(
        parent_escape.validate(),
        Err(ArtifactError::InvalidLayout { .. })
    ));
    assert!(matches!(
        write_bundle_artifacts(
            &bundle,
            &parent_escape,
            "Nested",
            &SmtConfig::new(path_string(&fixture)),
            &lean
        ),
        Err(ArtifactError::InvalidLayout { .. })
    ));
    assert!(!root.join("bad-parent").exists());

    for reserved in ["lakefile.lean", "lean-toolchain"] {
        let mut conflicting = ArtifactLayout::new(root.join(format!("bad-{reserved}")));
        conflicting.lean_dir = conflicting.root.join(reserved);
        assert!(
            matches!(
                conflicting.validate(),
                Err(ArtifactError::InvalidLayout { .. })
            ),
            "reserved dir {reserved} must be refused"
        );
        assert!(matches!(
            write_bundle_artifacts(
                &bundle,
                &conflicting,
                "Nested",
                &SmtConfig::new(path_string(&fixture)),
                &lean
            ),
            Err(ArtifactError::InvalidLayout { .. })
        ));
    }
    let mut root_module = ArtifactLayout::new(root.join("bad-reserved-module"));
    root_module.lean_dir = root_module.root.clone();
    assert!(matches!(
        write_bundle_artifacts(
            &bundle,
            &root_module,
            "lakefile",
            &SmtConfig::new(path_string(&fixture)),
            &lean
        ),
        Err(ArtifactError::InvalidLayout { .. })
    ));

    // `./near` and empty roots are typed InvalidLayout errors before any write.
    let near_relative = root.join("near-relative");
    let near_spec = near_relative
        .strip_prefix(&root)
        .expect("relative")
        .to_path_buf();
    let near_root_string = format!("./{}", near_spec.display());
    let mut near_layout = ArtifactLayout::new(&near_root_string);
    near_layout.lean_dir = PathBuf::from(format!("{}/lean", near_spec.display()));
    let near_error = near_layout
        .validate()
        .expect_err("./near layout must be InvalidLayout");
    assert!(matches!(near_error, ArtifactError::InvalidLayout { .. }));
    assert_eq!(
        write_bundle_artifacts(
            &bundle,
            &near_layout,
            "K",
            &SmtConfig::new(path_string(&fixture)),
            &lean
        ),
        Err(near_error),
        "write and validation errors must agree"
    );
    assert!(
        !near_relative.exists(),
        "invalid ./near layout must write nothing"
    );
    assert!(!Path::new("near-relative").exists());
    let mut empty_layout = ArtifactLayout::new("");
    empty_layout.lean_dir = PathBuf::from("lean");
    let empty_error = empty_layout
        .validate()
        .expect_err("empty root must be InvalidLayout");
    assert!(matches!(empty_error, ArtifactError::InvalidLayout { .. }));
    assert_eq!(
        write_bundle_artifacts(
            &bundle,
            &empty_layout,
            "K",
            &SmtConfig::new(path_string(&fixture)),
            &lean
        ),
        Err(empty_error)
    );
    // Generated paths must not collide with other configured directories or
    // their ancestors; both writers reject before creating anything.
    for (case_name, nested) in [
        ("generated-conflict-1", false),
        ("generated-conflict-2", true),
    ] {
        let conflict_root = root.join(case_name);
        let mut generated_conflict = ArtifactLayout::new(&conflict_root);
        let mut kani_dir = generated_conflict.lean_dir.join("M.lean");
        if nested {
            kani_dir = kani_dir.join("nested");
        }
        generated_conflict.kani_dir = kani_dir;
        let dry_error = dry_run_bundle_artifacts(
            &bundle,
            &generated_conflict,
            "M",
            &SmtConfig::new(path_string(&fixture)),
            &lean,
        )
        .expect_err("generated path conflict must be InvalidLayout");
        assert!(
            matches!(dry_error, ArtifactError::InvalidLayout { .. }),
            "unexpected dry error: {dry_error:?}"
        );
        let write_error = write_bundle_artifacts(
            &bundle,
            &generated_conflict,
            "M",
            &SmtConfig::new(path_string(&fixture)),
            &lean,
        )
        .expect_err("generated path conflict must be InvalidLayout");
        assert_eq!(write_error, dry_error);
        assert!(
            !conflict_root.exists(),
            "generated path conflict must return before any write"
        );
    }

    for (root_suffix, lean_relative) in [("a/./out", "a/./out/lean"), ("b/out", "b/out/sub/./lean")]
    {
        let raw_root = format!("{}/{}", root.display(), root_suffix);
        let raw_lean = format!("{}/{}", root.display(), lean_relative);
        let mut raw_layout = ArtifactLayout::new(&raw_root);
        raw_layout.lean_dir = PathBuf::from(&raw_lean);
        let error = raw_layout
            .validate()
            .expect_err("raw dot layout must be InvalidLayout");
        assert!(
            matches!(error, ArtifactError::InvalidLayout { .. }),
            "unexpected layout error: {error:?}"
        );
        assert_eq!(
            dry_run_bundle_artifacts(
                &bundle,
                &raw_layout,
                "K",
                &SmtConfig::new(path_string(&fixture)),
                &lean
            ),
            Err(error.clone()),
            "dry run must return the same InvalidLayout"
        );
        assert_eq!(
            write_bundle_artifacts(
                &bundle,
                &raw_layout,
                "K",
                &SmtConfig::new(path_string(&fixture)),
                &lean
            ),
            Err(error),
            "write must return the same InvalidLayout"
        );
        assert!(
            !root.join("a").exists(),
            "raw dot layout must write nothing"
        );
        assert!(
            !root.join("b").exists(),
            "raw dot layout must write nothing"
        );
    }

    // Hand-edited absolute input / cwd inconsistency is refused before probe.
    let probe_marker = root.join("edited-probe");
    let edited_fixture = root.join("edited-tool.sh");
    let edited_script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/edited-probe\" || exit $?\nexit 0";
    write_executable(&edited_fixture, edited_script);
    let edited_bundle = test_bundle("edited");
    let edited_lean = LeanConfig {
        executable: "lean".into(),
        args: Vec::new(),
        driver: LeanDriver::LakeEnv,
        lake_executable: path_string(&edited_fixture),
        lake_args: Vec::new(),
    };
    let edited_batch = write_bundle_artifacts(
        &edited_bundle,
        &ArtifactLayout::new(root.join("edited-artifacts")),
        "Edited",
        &SmtConfig::new(path_string(&edited_fixture)),
        &edited_lean,
    )
    .expect("edited artifacts");
    let mut edited_plan = plan_of_kind(&edited_batch, CommandKind::Lean);
    edited_plan.input_files[0] = path_string(&root.join("elsewhere.lean"));
    edited_plan.args[2] = edited_plan.input_files[0].clone();
    let result = LocalProcessRunner::new().run(&edited_plan);
    assert_refused_exact(
        &result,
        &probe_marker,
        &root.join("edited-check-never"),
        "unsupported invocation: relative module must be relative",
    );
}

#[test]
fn non_utf8_snapshot_refusal_has_documented_string_boundary() {
    let root = temp_root("nonutf-boundary");
    let bad = root.join(OsString::from_vec(b"bad-\xff".to_vec()));
    fs::create_dir_all(&bad).expect("bad dir");
    let output = run_isolated("existing_nonutf", &root, bad.as_os_str(), Some(&root));
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = fs::read_to_string(root.join("child-stderr")).expect("child stderr");
    assert_eq!(stderr, "snapshot path is not valid UTF-8");
    assert!(!root.join("probe-marker").exists());
    assert!(!root.join("check-marker").exists());
    assert_eq!(fs::read_dir(&bad).expect("bad dir readable").count(), 0);
}

#[test]
fn every_admitted_and_refused_argument_production_is_pinned() {
    let root = temp_root("argument-table");
    let log = root.join("argv-log");
    let fixture = root.join("tool.sh");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\n\
         fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\n\
         case \"$1\" in --version|-version) printf 'fixture 1\\n' || fx \"printf version\"; exit 0;; esac\n\
         printf '%s\\n' \"$@\" > \"$root/argv-log\" || fx \"printf argv\"\n\
         pwd >> \"$root/argv-log\" || fx \"pwd\"\n\
         touch \"$root/marker\" || fx \"touch marker\"\n\
         case \"$1\" in --harness) printf 'VERIFICATION:- SUCCESSFUL\\n' || fx \"printf harness\";; env) :;; *) printf 'unsat\\n' || fx \"printf unsat\";; esac\n\
         exit 0";
    write_executable(&fixture, script);
    let fixture_string = path_string(&fixture);

    // SMT without option.
    let root_smt = root.join("smt-no-flag");
    fs::create_dir_all(&root_smt).expect("root");
    let batch = write_bundle_artifacts(
        &test_bundle("u26"),
        &ArtifactLayout::new(root_smt.join("artifacts")),
        "U26",
        &SmtConfig::new(&fixture_string),
        &LeanConfig::default(),
    )
    .expect("smt batch");
    let plan = plan_of_kind(&batch, CommandKind::Smt);
    assert_eq!(plan.args.len(), 1);
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "admitted SMT no-flag control",
    );
    assert_eq!(
        result.status,
        ExecutionStatus::Unsat,
        "stderr: {}",
        result.stderr
    );
    assert_eq!(result.stdout, "unsat\n");
    assert_eq!(result.stderr, "");
    assert_eq!(result.exit_code, Some(0));
    let recorded = fs::read_to_string(&log).expect("argv log");
    let snapshot = recorded.lines().next().expect("snapshot operand");
    assert!(Path::new(snapshot).is_absolute());
    assert_ne!(snapshot, plan.input_files[0]);
    assert!(!Path::new(snapshot).exists());
    assert!(recorded.lines().count() >= 2);
    let _ = fs::remove_file(&log);

    // SMT with -smt2.
    let root_smt_flag = root.join("smt-flag");
    fs::create_dir_all(&root_smt_flag).expect("root");
    let batch = write_bundle_artifacts(
        &test_bundle("u26"),
        &ArtifactLayout::new(root_smt_flag.join("artifacts")),
        "U26",
        &SmtConfig::new(&fixture_string).with_arg("-smt2"),
        &LeanConfig::default(),
    )
    .expect("smt flag batch");
    let plan = plan_of_kind(&batch, CommandKind::Smt);
    assert_eq!(plan.args.len(), 2);
    assert_eq!(plan.args[0], "-smt2");
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "admitted SMT flag control",
    );
    assert_eq!(
        result.status,
        ExecutionStatus::Unsat,
        "stderr: {}",
        result.stderr
    );
    let recorded = fs::read_to_string(&log).expect("argv log");
    let lines = recorded.lines().collect::<Vec<_>>();
    assert_eq!(lines[0], "-smt2");
    assert!(Path::new(lines[1]).is_absolute());
    assert!(!Path::new(lines[1]).exists());
    let _ = fs::remove_file(&log);

    // Kani production and selector identity.
    let root_kani = root.join("kani");
    fs::create_dir_all(&root_kani).expect("root");
    let batch = write_bundle_artifacts(
        &test_bundle("u26"),
        &ArtifactLayout::new(root_kani.join("artifacts")),
        "U26",
        &SmtConfig::new(&fixture_string),
        &LeanConfig::default(),
    )
    .expect("kani batch");
    let mut plan = plan_of_kind(&batch, CommandKind::Kani);
    plan.executable = fixture_string.clone();
    assert_eq!(plan.args[0], "--harness");
    assert_eq!(plan.args.len(), 3);
    let binding = plan.binding.as_ref().expect("binding");
    assert_eq!(binding.selector(), Some(plan.args[1].as_str()));
    assert_eq!(binding.driver(), None);
    let selector = plan.args[1].clone();
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_kani(
        &result,
        ExecutionStatus::Success,
        common::execution::KANI_SUCCESS,
        "admitted Kani control",
    );
    assert_eq!(
        result.status,
        ExecutionStatus::Success,
        "stderr: {}",
        result.stderr
    );
    assert_eq!(result.stdout, "VERIFICATION:- SUCCESSFUL\n");
    assert_eq!(result.stderr, "");
    assert_eq!(result.exit_code, Some(0));
    let recorded = fs::read_to_string(&log).expect("argv log");
    let lines = recorded.lines().collect::<Vec<_>>();
    assert_eq!(lines[0], "--harness");
    assert_eq!(lines[1], selector);
    assert!(Path::new(lines[2]).is_absolute());
    assert!(!Path::new(lines[2]).exists());
    let _ = fs::remove_file(&log);

    // Lean Direct production.
    let root_direct = root.join("direct");
    fs::create_dir_all(&root_direct).expect("root");
    let batch = lean_batch(&root_direct, &fixture, LeanDriver::Direct, "U26");
    let plan = plan_of_kind(&batch, CommandKind::Lean);
    assert_eq!(
        plan.binding.as_ref().expect("binding").driver(),
        Some(LeanDriver::Direct)
    );
    assert_eq!(plan.binding.as_ref().expect("binding").selector(), None);
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Success,
        "unsat\n",
        "admitted Lean Direct control",
    );
    assert_eq!(
        result.status,
        ExecutionStatus::Success,
        "stderr: {}",
        result.stderr
    );
    assert_eq!(result.stdout, "unsat\n");
    assert_eq!(result.stderr, "");
    assert_eq!(result.exit_code, Some(0));
    let recorded = fs::read_to_string(&log).expect("argv log");
    let lines = recorded.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 2, "one snapshot argument plus pwd");
    assert!(Path::new(lines[0]).is_absolute());
    assert!(lines[0].ends_with(".lean"));
    assert!(!Path::new(lines[0]).exists());
    let _ = fs::remove_file(&log);
    let mut direct_cardinality = plan.clone();
    direct_cardinality
        .input_files
        .push(plan.input_files[0].clone());
    let result = LocalProcessRunner::new().run(&direct_cardinality);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert_eq!(
        result.stderr,
        "unsupported invocation: Lean Direct requires exactly one checked input"
    );
    let direct_extra = root_direct.join("absolute_extra");
    fs::write(&direct_extra, b"extra").expect("direct extra file");
    let direct_marker = root.join("marker");
    let _ = fs::remove_file(&direct_marker);
    let mut direct_env = plan.clone();
    direct_env.args = vec![
        "env".into(),
        path_string(&direct_extra),
        plan.input_files[0].clone(),
    ];
    let result = LocalProcessRunner::new().run(&direct_env);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert_eq!(
        result.stderr,
        format!("unexpected file argument 1: {}", direct_extra.display())
    );
    assert!(
        !direct_marker.exists(),
        "Direct env/extra-file refusal must happen before probe/spawn"
    );

    // LakeEnv production, including its cwd.
    let root_lake = root.join("lake");
    fs::create_dir_all(&root_lake).expect("root");
    let batch = lean_batch(&root_lake, &fixture, LeanDriver::LakeEnv, "U26");
    let plan = plan_of_kind(&batch, CommandKind::Lean);
    assert_eq!(plan.args, vec!["env", "lean", "lean/U26.lean"]);
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_lean_stdout(&result, "", "admitted LakeEnv control");
    common::execution::assert_trusted_success(&result, "admitted LakeEnv control");
    assert_eq!(
        result.status,
        ExecutionStatus::Success,
        "stderr: {}",
        result.stderr
    );
    let recorded = fs::read_to_string(&log).expect("argv log");
    let lines = recorded.lines().collect::<Vec<_>>();
    assert_eq!(&lines[..3], &["env", "lean", "lean/U26.lean"]);
    let check_root = Path::new(lines[3]);
    assert!(check_root.is_absolute());
    assert_ne!(check_root, root_lake.join("artifacts").as_path());
    assert!(!check_root.exists(), "check root cleaned");
    let _ = fs::remove_file(&log);

    // Default-deny production table: all fail before probe/spawn.
    let refuse_root = temp_root("argument-refuse");
    let probe_marker = refuse_root.join("probe-marker");
    let check_marker = refuse_root.join("check-marker");
    let refuse_fixture = refuse_root.join("tool.sh");
    let refuse_script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/probe-marker\" || exit $?\ntouch \"$root/check-marker\" || exit $?\nexit 0";
    write_executable(&refuse_fixture, refuse_script);
    let refuse_batch = smt_batch(&refuse_root, &refuse_fixture);
    let smt_plan = plan_of_kind(&refuse_batch, CommandKind::Smt);
    let smt_input = smt_plan.input_files[0].clone();
    let smt_operand = Path::new(&smt_input)
        .file_name()
        .and_then(OsStr::to_str)
        .expect("file name")
        .to_string();
    for args in [
        vec!["--version".into(), smt_operand.clone()],
        vec!["-version".into(), smt_operand.clone()],
        vec!["--smt2".into(), smt_operand.clone()],
        vec!["-smt2".into(), "-smt2".into(), smt_operand.clone()],
        vec!["--unknown".into(), smt_operand.clone()],
    ] {
        let mut edited = smt_plan.clone();
        edited.args = args;
        let result = LocalProcessRunner::new().run(&edited);
        assert_refused_exact(
            &result,
            &probe_marker,
            &check_marker,
            "unsupported invocation: SMT accepts only the optional -smt2 flag before the checked input",
        );
    }
    let mut smt_cardinality = smt_plan.clone();
    smt_cardinality
        .input_files
        .push(smt_plan.input_files[0].clone());
    let result = LocalProcessRunner::new().run(&smt_cardinality);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "unsupported invocation: SMT requires exactly one checked input",
    );
    for (config, expected_reason) in [
        (
            SmtConfig::new(path_string(&refuse_fixture)).with_arg("--version"),
            "SMT accepts only the optional -smt2 flag before the checked input",
        ),
        (
            SmtConfig::new(path_string(&refuse_fixture)).with_arg("-version"),
            "SMT accepts only the optional -smt2 flag before the checked input",
        ),
        (
            SmtConfig::new(path_string(&refuse_fixture)).with_arg("--smt2"),
            "SMT accepts only the optional -smt2 flag before the checked input",
        ),
        (
            SmtConfig::new(path_string(&refuse_fixture))
                .with_arg("-smt2")
                .with_arg("-smt2"),
            "SMT accepts only the optional -smt2 flag before the checked input",
        ),
        (
            SmtConfig::new("./relative-tool"),
            "SMT executable must be absolute or a bare PATH name",
        ),
        (
            SmtConfig::new("dir/tool"),
            "SMT executable must be absolute or a bare PATH name",
        ),
        (SmtConfig::new(""), "SMT executable is empty"),
        (SmtConfig::new("-option"), "SMT executable is option-shaped"),
        (
            SmtConfig::new("line\nbreak"),
            "SMT executable contains control characters",
        ),
    ] {
        let script_path = refuse_root
            .join("artifacts")
            .join("smt")
            .join("0000-law.smt2");
        let error = InvocationPlan::smt(&config, &script_path)
            .expect_err("invalid SMT config must be refused");
        assert_constructor_reason(error, expected_reason);
    }
    for (selector, expected_reason) in [
        ("", "kani selector is empty"),
        ("-bad", "kani selector is option-shaped"),
        (
            "bad name",
            "kani selector contains whitespace or control characters",
        ),
        ("bad/name", "kani selector contains a path separator"),
        ("bad\\name", "kani selector contains a path separator"),
        (
            "bad\tname",
            "kani selector contains whitespace or control characters",
        ),
    ] {
        let error = InvocationPlan::kani(&KaniConfig::default(), &smt_input, selector)
            .expect_err("invalid selector must be refused");
        assert_constructor_reason(error, expected_reason);
    }
    for (config, expected_reason) in [
        (
            KaniConfig::new(path_string(&refuse_fixture)).with_arg("--harness"),
            "Kani accepts only --harness <selector> <checked input>",
        ),
        (
            KaniConfig::new("./relative"),
            "Kani executable must be absolute or a bare PATH name",
        ),
        (KaniConfig::new(""), "Kani executable is empty"),
    ] {
        let error = InvocationPlan::kani(&config, &smt_input, "harness")
            .expect_err("invalid Kani config must be refused");
        assert_constructor_reason(error, expected_reason);
    }
    for (config, expected_reason) in [
        (
            LeanConfig::default().with_arg("--version"),
            "Lean Direct accepts no arguments",
        ),
        (
            LeanConfig::default().with_arg("-version"),
            "Lean Direct accepts no arguments",
        ),
        (
            LeanConfig::new("./relative"),
            "Lean executable must be absolute or a bare PATH name",
        ),
        (LeanConfig::new(""), "Lean executable is empty"),
    ] {
        let error = InvocationPlan::lean(&config, &smt_input)
            .expect_err("invalid Lean config must be refused");
        assert_constructor_reason(error, expected_reason);
    }

    // Kani selector changed from its binding and malformed Kani arguments.
    let kani_root = temp_root("kani-refuse");
    let kani_probe = kani_root.join("probe-marker");
    let kani_check = kani_root.join("check-marker");
    let kani_fixture = kani_root.join("tool.sh");
    let kani_script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/probe-marker\" || exit $?\ntouch \"$root/check-marker\" || exit $?\nexit 0";
    write_executable(&kani_fixture, kani_script);
    let kani_batch = write_bundle_artifacts(
        &test_bundle("u26"),
        &ArtifactLayout::new(kani_root.join("artifacts")),
        "U26",
        &SmtConfig::new(path_string(&kani_fixture)),
        &LeanConfig::default(),
    )
    .expect("kani batch");
    let mut kani_plan = plan_of_kind(&kani_batch, CommandKind::Kani);
    kani_plan.executable = path_string(&kani_fixture);
    let kani_operand = kani_plan.input_files[0]
        .rsplit('/')
        .next()
        .expect("operand")
        .to_string();
    let mut kani_cardinality = kani_plan.clone();
    kani_cardinality
        .input_files
        .push(kani_plan.input_files[0].clone());
    let result = LocalProcessRunner::new().run(&kani_cardinality);
    assert_refused_exact(
        &result,
        &kani_probe,
        &kani_check,
        "unsupported invocation: Kani requires exactly one checked input",
    );
    for (args, expected_stderr) in [
        (
            vec!["--harness".into(), kani_operand.clone()],
            "unsupported invocation: Kani requires --harness <selector> <checked input>",
        ),
        (
            vec![
                "--harness".into(),
                kani_plan.args[1].clone(),
                kani_plan.args[1].clone(),
                kani_operand.clone(),
            ],
            "unsupported invocation: Kani requires --harness <selector> <checked input>",
        ),
        (
            vec![
                "--harness".into(),
                "changed_selector".into(),
                kani_operand.clone(),
            ],
            "unsupported invocation: Kani selector does not match the binding",
        ),
        (
            vec!["--harness".into(), "-option".into(), kani_operand.clone()],
            "unsupported invocation: kani selector is option-shaped",
        ),
        (
            vec![
                "--harness".into(),
                kani_plan.args[1].clone(),
                "--version".into(),
                kani_operand.clone(),
            ],
            "unsupported invocation: Kani requires --harness <selector> <checked input>",
        ),
    ] {
        let mut edited = kani_plan.clone();
        edited.args = args;
        let result = LocalProcessRunner::new().run(&edited);
        assert_refused_exact(&result, &kani_probe, &kani_check, expected_stderr);
    }
    let mut bad_exec = smt_plan.clone();
    bad_exec.executable = "./tool".into();
    let result = LocalProcessRunner::new().run(&bad_exec);
    assert_refused_exact(
        &result,
        &probe_marker,
        &check_marker,
        "unsupported invocation: SMT executable must be absolute or a bare PATH name",
    );
}

#[test]
fn silent_success_and_negative_version_fallback_are_nonfatal() {
    // Silent-success executable: missing version metadata is nonfatal and
    // checking still runs after the nonexpired probe.
    let silent_root = temp_root("silent-probe");
    let silent_fixture = silent_root.join("tool.sh");
    let silent_script =
        "case \"$1\" in --version|-version) exit 0;; esac\nprintf 'unsat\\n'\nexit 0";
    write_executable(&silent_fixture, silent_script);
    let silent_batch = smt_batch(&silent_root, &silent_fixture);
    let silent_plan = plan_of_kind(&silent_batch, CommandKind::Smt);
    let silent = LocalProcessRunner::new().run(&silent_plan);
    common::execution::assert_smt(
        &silent,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "silent probe control",
    );
    assert_eq!(
        silent.status,
        ExecutionStatus::Unsat,
        "stderr: {}",
        silent.stderr
    );
    assert_eq!(silent.backend_version, None);
    assert!(silent.is_trusted_success());

    // Fallback -version probe returns the metadata when --version contributes none.
    let fallback_root = temp_root("fallback-probe");
    let fallback_fixture = fallback_root.join("tool.sh");
    let fallback_script = "case \"$1\" in --version) exit 1;; -version) printf 'fallback 2\\n'; exit 0;; esac\nprintf 'unsat\\n'\nexit 0";
    write_executable(&fallback_fixture, fallback_script);
    let fallback_batch = smt_batch(&fallback_root, &fallback_fixture);
    let fallback_plan = plan_of_kind(&fallback_batch, CommandKind::Smt);
    let fallback = LocalProcessRunner::new().run(&fallback_plan);
    common::execution::assert_smt(
        &fallback,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "fallback probe control",
    );
    assert_eq!(
        fallback.status,
        ExecutionStatus::Unsat,
        "stderr: {}",
        fallback.stderr
    );
    assert_eq!(fallback.backend_version.as_deref(), Some("fallback 2"));
    assert!(fallback.is_trusted_success());
}

#[test]
fn trusted_executable_limitation_is_documented_and_demonstrated() {
    // The configured prover executable is trusted to implement the admitted
    // CLI semantics. The grammar proves argument roles, not that an arbitrary
    // executable reads or checks the staged bytes.
    assert!(
        include_str!("../src/runner.rs").contains("Trust limitation"),
        "runner must document the trusted-executable limitation"
    );
    assert!(
        include_str!("../src/command.rs").contains("trusted to implement"),
        "command grammar must document the trusted-executable limitation"
    );
    let root = temp_root("trusted-limitation");
    let fixture = root.join("tool.sh");
    // Deliberately ignores every operand and never opens the checked input.
    let script = "case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\nprintf 'unsat\\n'\nexit 0";
    write_executable(&fixture, script);
    let batch = smt_batch(&root, &fixture);
    let plan = plan_of_kind(&batch, CommandKind::Smt);
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "trusted executable limitation control",
    );
    assert_eq!(result.status, ExecutionStatus::Unsat);
    assert_eq!(result.stdout, "unsat\n");
    assert_eq!(result.stderr, "");
    assert!(result.is_trusted_success());
    let obligation = test_obligation();
    assert!(
        result
            .certificate_for(0, &obligation)
            .expect("bound statement should not error")
            .is_some(),
        "the trusted executable limitation accepts a fixture that never reads its input"
    );
}

#[test]
fn every_exit_cleans_only_owned_paths() {
    let root = temp_root("cleanup");
    let tmp = root.join("tmp");
    fs::create_dir_all(&tmp).expect("tmp");
    let non_owned_file = tmp.join("non-owned-file");
    fs::write(&non_owned_file, b"keep me").expect("non-owned file");
    let non_owned_dir = tmp.join("non-owned-dir");
    fs::create_dir_all(&non_owned_dir).expect("non-owned dir");
    fs::write(non_owned_dir.join("inner"), b"keep").expect("inner");
    let output = run_isolated("cleanup_suite", &root, tmp.as_os_str(), Some(&root));
    assert!(
        output.status.success(),
        "isolated child failed:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::read(&non_owned_file).expect("non-owned kept"),
        b"keep me"
    );
    assert_eq!(
        fs::read(non_owned_dir.join("inner")).expect("non-owned inner"),
        b"keep"
    );
    let entries = fs::read_dir(&tmp)
        .expect("tmp readable")
        .map(|entry| entry.expect("entry").file_name())
        .collect::<Vec<_>>();
    assert_eq!(
        entries.len(),
        2,
        "only non-owned paths should remain: {entries:?}"
    );
}

#[test]
fn subsequent_run_rejects_each_changed_source_input_before_probe() {
    let root = temp_root("changed-sources");
    for index in 0..3 {
        let case_root = root.join(format!("case-{index}"));
        fs::create_dir_all(&case_root).expect("case root");
        let probe_marker = case_root.join("probe-marker");
        let check_marker = case_root.join("check-marker");
        let fixture = case_root.join("lake-tool.sh");
        let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/probe-marker\" || exit $?\ntouch \"$root/check-marker\" || exit $?\nprintf 'fixture 1\\n'\nexit 0";
        write_executable(&fixture, script);
        let batch = lean_batch(&case_root, &fixture, LeanDriver::LakeEnv, "Changed");
        let plan = plan_of_kind(&batch, CommandKind::Lean);
        let input = PathBuf::from(&plan.input_files[index]);

        // First execute successfully, then clear and verify all markers.
        let initial = LocalProcessRunner::new().run(&plan);
        common::execution::assert_lean(
            &initial,
            "fixture 1\n",
            "",
            "changed-source initial control",
        );
        assert_eq!(
            initial.status,
            ExecutionStatus::Success,
            "initial run failed: {}",
            initial.stderr
        );
        assert_eq!(initial.exit_code, Some(0));
        assert!(probe_marker.exists(), "initial probe marker");
        assert!(check_marker.exists(), "initial check marker");
        fs::remove_file(&probe_marker).expect("clear probe marker");
        fs::remove_file(&check_marker).expect("clear check marker");
        assert!(!probe_marker.exists());
        assert!(!check_marker.exists());

        // Mutate exactly one actual bound source, verify the mutation, then
        // require pre-probe refusal on rerun.
        let original = fs::read(&input).expect("source input");
        fs::write(&input, b"mutated source bytes\n").expect("mutate source");
        let mutated = fs::read(&input).expect("mutated read");
        assert_ne!(mutated, original, "mutation must be verified");
        let result = LocalProcessRunner::new().run(&plan);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        if index == 0 {
            assert!(
                result.stderr.starts_with("artifact changed after export:"),
                "unexpected stderr: {}",
                result.stderr
            );
        } else {
            assert_eq!(
                result.stderr,
                format!("project input changed after export: {}", input.display())
            );
        }
        assert!(
            !probe_marker.exists(),
            "changed input must be rejected before probe"
        );
        assert!(!check_marker.exists());
    }
}

// ---------------------------------------------------------------------------
// Isolated child driver for tests that must control TMPDIR without racing the
// parent process environment.
// ---------------------------------------------------------------------------

fn run_isolated(
    scenario: &str,
    root: &Path,
    tmp: &OsStr,
    cwd: Option<&Path>,
) -> std::process::Output {
    let mut command = Command::new(std::env::current_exe().expect("current test binary"));
    command
        .arg("--exact")
        .arg("isolated_child_driver")
        .arg("--nocapture")
        .env("U26_SCENARIO", scenario)
        .env("U26_ROOT", root)
        .env("TMPDIR", tmp);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    command.output().expect("isolated child should spawn")
}

fn child_smt_plan(root: &Path, fixture_body: &str) -> InvocationPlan {
    let fixture = root.join("tool.sh");
    write_executable(&fixture, fixture_body);
    let batch = smt_batch(root, &fixture);
    plan_of_kind(&batch, CommandKind::Smt)
}

const CHILD_FIXTURE_SCRIPT: &str = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/probe-marker\" || exit $?\ntouch \"$root/check-marker\" || exit $?\nprintf 'unsat\\n'\nexit 0";

#[test]
fn isolated_child_driver() {
    let Ok(scenario) = std::env::var("U26_SCENARIO") else {
        return;
    };
    let root = PathBuf::from(std::env::var_os("U26_ROOT").expect("U26_ROOT"));
    match scenario.as_str() {
        "relative_tmp" => {
            let recorded = root.join("snapshot-record");
            let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\n\
                 case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\n\
                 printf '%s\\n' \"$1\" > \"$root/snapshot-record\"\n\
                 [ -f \"$1\" ] || exit 7\n\
                 cat \"$1\" > \"$root/snapshot-content\" || exit $?\n\
                 printf 'unsat\\n'\nexit 0";
            let plan = child_smt_plan(&root, script);
            let result = LocalProcessRunner::new().run(&plan);
            common::execution::assert_smt(
                &result,
                ExecutionStatus::Unsat,
                common::execution::SMT_UNSAT,
                "relative TMPDIR snapshot control",
            );
            assert_eq!(
                result.status,
                ExecutionStatus::Unsat,
                "stderr: {}",
                result.stderr
            );
            let recorded_path = fs::read_to_string(&recorded)
                .expect("snapshot record")
                .trim()
                .to_string();
            assert!(Path::new(&recorded_path).is_absolute());
            assert!(!Path::new(&recorded_path).exists());
        }
        "nonexistent_nonutf"
        | "nonexistent_nonutf_traversal"
        | "existing_nonutf"
        | "missing_valid" => {
            let plan = child_smt_plan(&root, CHILD_FIXTURE_SCRIPT);
            let result = LocalProcessRunner::new().run(&plan);
            assert_eq!(result.status, ExecutionStatus::Failure);
            assert_eq!(result.exit_code, None);
            assert_eq!(result.stdout, "");
            fs::write(root.join("child-stderr"), &result.stderr).expect("write child stderr");
            assert!(!root.join("probe-marker").exists());
            assert!(!root.join("check-marker").exists());
            match scenario.as_str() {
                "nonexistent_nonutf" | "nonexistent_nonutf_traversal" => {
                    let tmp = PathBuf::from(std::env::var_os("TMPDIR").expect("TMPDIR"));
                    assert_eq!(result.stderr, "snapshot path is not valid UTF-8");
                    assert!(!tmp.exists());
                }
                "existing_nonutf" => {
                    let tmp = PathBuf::from(std::env::var_os("TMPDIR").expect("TMPDIR"));
                    assert_eq!(result.stderr, "snapshot path is not valid UTF-8");
                    assert_eq!(fs::read_dir(&tmp).expect("bad dir").count(), 0);
                }
                "missing_valid" => {
                    let tmp = PathBuf::from(std::env::var_os("TMPDIR").expect("TMPDIR"));
                    assert_ne!(result.stderr, "snapshot path is not valid UTF-8");
                    assert!(
                        result.stderr.contains("No such file or directory"),
                        "unexpected missing-dir stderr: {}",
                        result.stderr
                    );
                    assert!(!tmp.exists());
                }
                _ => unreachable!(),
            }
        }
        "lake_order" => {
            let check_marker = root.join("check-marker");
            let probe_empty_record = root.join("probe-empty-root-marker");
            let probe_version_record = root.join("probe-version-marker");
            let fixture = root.join("lake-tool.sh");
            let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\n\
                 fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\n\
                 case \"$1\" in --version|-version)\n\
                   parent=${PWD%/*}; if [ -z \"$parent\" ]; then parent=/; fi\n\
                   parent_entries=$(ls -A \"$parent\") || fx \"ls parent\"\n\
                   count=0\n\
                   if [ -n \"$parent_entries\" ]; then\n\
                     count=$(printf '%s\\n' \"$parent_entries\" | wc -l) || fx \"wc parent\"\n\
                   fi\n\
                   case \"$count\" in ''|*[!0-9]*) fx \"wc parent output: $count\";; esac\n\
                   [ \"$count\" -eq 1 ] || exit 11\n\
                   probe_name=$(basename \"$PWD\") || fx \"basename\"\n\
                   case \"$probe_name\" in ''|*[!A-Za-z0-9._-]*) fx \"basename output: $probe_name\";; esac\n\
                   case \"$probe_name\" in karpal-verify-probe-*) ;; *) exit 12;; esac\n\
                   root_entries=$(ls -A .; ls_status=$?; printf 'X'; exit $ls_status) || fx \"ls probe root\"\n\
                   root_entries=${root_entries%X}\n\
                   [ -z \"$root_entries\" ] || exit 14\n\
                   touch \"$root/probe-empty-root-marker\" || fx \"touch probe-empty-root-marker\"\n\
                   printf 'fixture 1\\n' > \"$root/probe-version-marker\" || fx \"printf probe-version-marker\"\n\
                   printf 'fixture 1\\n' || fx \"printf probe version\"\n\
                   exit 0\n\
                 esac\n\
                 [ -f lakefile.lean ] || exit 4\n\
                 [ -f lean-toolchain ] || exit 5\n\
                 [ -f \"$3\" ] || exit 6\n\
                 touch \"$root/check-marker\" || fx \"touch check-marker\"\n\
                 exit 0";
            write_executable(&fixture, script);
            let lean = LeanConfig {
                executable: "lean".into(),
                args: Vec::new(),
                driver: LeanDriver::LakeEnv,
                lake_executable: path_string(&fixture),
                lake_args: Vec::new(),
            };
            let batch = write_bundle_artifacts(
                &test_bundle("order"),
                &ArtifactLayout::new(root.join("artifacts")),
                "Order",
                &SmtConfig::new(path_string(&fixture)),
                &lean,
            )
            .expect("order artifacts");
            let plan = plan_of_kind(&batch, CommandKind::Lean);
            let result = LocalProcessRunner::new().run(&plan);
            common::execution::assert_lean_stdout(&result, "", "lake order control");
            common::execution::assert_trusted_success(&result, "lake order control");
            assert_eq!(
                result.status,
                ExecutionStatus::Success,
                "stderr: {}",
                result.stderr
            );
            assert_eq!(
                result.backend_version.as_deref(),
                Some("fixture 1"),
                "successful probe must report the exact version"
            );
            assert!(
                probe_empty_record.exists(),
                "probe observed an empty owned root"
            );
            assert_eq!(
                fs::read_to_string(&probe_version_record).expect("probe version record"),
                "fixture 1\n"
            );
            assert!(check_marker.exists());
        }
        "cleanup_suite" => {
            let tmp_base = PathBuf::from(std::env::var_os("TMPDIR").expect("TMPDIR"));
            let assert_clean = |label: &str| {
                let entries = fs::read_dir(&tmp_base)
                    .expect("tmp readable")
                    .map(|entry| entry.expect("entry").file_name())
                    .filter(|name| {
                        let name = name.to_string_lossy();
                        name != "non-owned-file" && name != "non-owned-dir"
                    })
                    .collect::<Vec<_>>();
                assert!(
                    entries.is_empty(),
                    "{label} leaked owned paths: {entries:?}"
                );
            };

            // Normal completion, source preservation and recursive cleanup.
            let normal_root = root.join("normal");
            fs::create_dir_all(&normal_root).expect("normal root");
            let normal_fixture = normal_root.join("tool.sh");
            let normal_script = "case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\ncat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0";
            write_executable(&normal_fixture, normal_script);
            let normal_batch = smt_batch(&normal_root, &normal_fixture);
            let normal_plan = plan_of_kind(&normal_batch, CommandKind::Smt);
            let normal_source = fs::read(&normal_plan.input_files[0])
                .expect("normal bound source should be readable");
            let result = LocalProcessRunner::new().run(&normal_plan);
            common::execution::assert_smt(
                &result,
                ExecutionStatus::Unsat,
                common::execution::SMT_UNSAT,
                "cleanup normal control",
            );
            assert_eq!(result.status, ExecutionStatus::Unsat);
            assert_eq!(
                fs::read(&normal_plan.input_files[0]).expect("normal bound source preserved"),
                normal_source
            );
            assert_clean("normal completion");

            // Spawn failure after staging.
            let spawn_root = root.join("spawn");
            fs::create_dir_all(&spawn_root).expect("spawn root");
            let missing_tool = spawn_root.join("missing-tool");
            let spawn_batch = write_bundle_artifacts(
                &test_bundle("spawn"),
                &ArtifactLayout::new(spawn_root.join("artifacts")),
                "Spawn",
                &SmtConfig::new(path_string(&missing_tool)),
                &LeanConfig::default(),
            )
            .expect("spawn artifacts");
            let spawn_plan = plan_of_kind(&spawn_batch, CommandKind::Smt);
            let source = fs::read(&spawn_plan.input_files[0]).expect("spawn source");
            let result = LocalProcessRunner::new().run(&spawn_plan);
            assert_eq!(result.status, ExecutionStatus::Failure);
            assert_eq!(result.exit_code, None);
            assert_eq!(result.stdout, "");
            assert_eq!(
                fs::read(&spawn_plan.input_files[0]).expect("source"),
                source
            );
            assert_clean("spawn failure");

            // Timeout while the checker sleeps: both probe and checker markers
            // are present, distinguishing checker timeout from probe expiry.
            let timeout_root = root.join("timeout");
            fs::create_dir_all(&timeout_root).expect("timeout root");
            let timeout_probe = timeout_root.join("probe-marker");
            let timeout_check = timeout_root.join("check-marker");
            let timeout_fixture = timeout_root.join("tool.sh");
            // Observational exceptions 1 and 2: the runner kills the checker
            // at the deadline (`src/runner.rs:2078-2095`, `2100-2118`), so the
            // post-hold exit is not observable through the runner, and a
            // process that exits inside the last polling margin before any
            // deadline is reported as a deadline failure with `exit_code:
            // None` (`2076-2096`, poll step `2120`). The 600 ms budget is a
            // measured improvement for an immediate pre-hold exit, not a
            // guarantee (see module note).
            let timeout_script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/probe-marker\" || exit $?; printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/check-marker\" || exit $?\nsleep 2\nprintf 'unsat\\n'\nexit 0";
            write_executable(&timeout_fixture, timeout_script);
            let timeout_batch = smt_batch(&timeout_root, &timeout_fixture);
            let timeout_plan = plan_of_kind(&timeout_batch, CommandKind::Smt);
            let timeout_source = fs::read(&timeout_plan.input_files[0]).expect("timeout source");
            let timeout_started = Instant::now();
            let result = LocalProcessRunner::new()
                .with_deadline(Duration::from_millis(600))
                .run(&timeout_plan);
            let timeout_elapsed = timeout_started.elapsed();
            assert_eq!(result.status, ExecutionStatus::Failure);
            assert_eq!(result.exit_code, None);
            assert_eq!(result.stdout, "");
            assert_eq!(
                result.stderr, "deadline exceeded after 600ms",
                "timeout stderr"
            );
            assert!(
                timeout_elapsed >= Duration::from_millis(600),
                "timeout checker must draw on the deadline: {timeout_elapsed:?}"
            );
            assert!(timeout_probe.exists(), "timeout probe must have run");
            assert!(
                timeout_check.exists(),
                "timeout checker must have started before expiry"
            );
            assert_eq!(
                fs::read(&timeout_plan.input_files[0]).expect("timeout source preserved"),
                timeout_source
            );
            assert_clean("timeout");

            // Probe expiry prevents check staging and cleans the probe root:
            // probe marker exists while the checker marker is absent.
            let probe_root = root.join("probe-expiry");
            fs::create_dir_all(&probe_root).expect("probe root");
            let probe_fixture = probe_root.join("tool.sh");
            let probe_marker = probe_root.join("probe-marker");
            let check_marker = probe_root.join("check-marker");
            // Observational exceptions 1, 2 and 4: the sleeping probe is
            // killed at the deadline and its discarded streams are not
            // observable (`src/runner.rs:4238`, `4247-4265`, `4274-4276`); the
            // main checker never starts. The 600 ms budget is a measured
            // improvement, not a guarantee; the polling-margin limitation
            // applies to every budget (see module note).
            let probe_script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/probe-marker\" || exit $?; sleep 2; exit 0;; esac\ntouch \"$root/check-marker\" || exit $?\nprintf 'unsat\\n'\nexit 0";
            write_executable(&probe_fixture, probe_script);
            let probe_batch = smt_batch(&probe_root, &probe_fixture);
            let probe_plan = plan_of_kind(&probe_batch, CommandKind::Smt);
            let probe_source = fs::read(&probe_plan.input_files[0]).expect("probe source");
            let probe_started = Instant::now();
            let result = LocalProcessRunner::new()
                .with_deadline(Duration::from_millis(600))
                .run(&probe_plan);
            let probe_elapsed = probe_started.elapsed();
            assert_eq!(result.status, ExecutionStatus::Failure);
            assert_eq!(result.exit_code, None);
            assert_eq!(result.stdout, "");
            assert_eq!(
                result.stderr, "deadline exceeded after 600ms",
                "probe expiry stderr"
            );
            assert!(
                probe_elapsed >= Duration::from_millis(600),
                "probe expiry must draw on the deadline: {probe_elapsed:?}"
            );
            assert!(probe_marker.exists(), "probe must have started");
            assert!(
                !check_marker.exists(),
                "checker must not run after probe expiry"
            );
            assert_eq!(
                fs::read(&probe_plan.input_files[0]).expect("probe source preserved"),
                probe_source
            );
            assert_clean("probe expiry");

            // Overlapping identical Lake runs synchronize on distinct live
            // roots and staged files before release, then clean recursively
            // while preserving all three original bound sources.
            let lake_root = root.join("overlap");
            fs::create_dir_all(&lake_root).expect("lake root");
            let sync_dir = lake_root.join("sync");
            fs::create_dir_all(&sync_dir).expect("sync dir");
            let roots_log = lake_root.join("roots.log");
            let lake_fixture = lake_root.join("lake-tool.sh");
            let lake_script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\n\
                 fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\n\
                 roots=\"$root/roots.log\"\n\
                 sync=\"$root/sync\"\n\
                 case \"$1\" in --version|-version) printf 'fixture 1\\n' || fx \"printf version\"; exit 0;; esac\n\
                 printf '%s\\n' \"$PWD\" >> \"$roots\" || fx \"printf roots\"\n\
                 i=0\n\
                 while :; do\n\
                   root_count=$(wc -l < \"$roots\") || fx \"wc roots\"\n\
                   case \"$root_count\" in ''|*[!0-9]*) fx \"wc roots output: $root_count\";; esac\n\
                   [ \"$root_count\" -lt 2 ] || break\n\
                   i=$((i+1)); [ \"$i\" -gt 4000 ] && exit 9; sleep 0.002\n\
                 done\n\
                 other=\"\"\n\
                 while IFS= read -r line; do [ \"$line\" != \"$PWD\" ] && other=\"$line\"; done < \"$roots\"\n\
                 [ -n \"$other\" ] || exit 8\n\
                 [ -f \"$other/$3\" ] || exit 10\n\
                 [ -f \"$other/lakefile.lean\" ] || exit 15\n\
                 [ -f \"$other/lean-toolchain\" ] || exit 16\n\
                 probe_leaf=$(basename \"$PWD\") || fx \"basename\"\n\
                 case \"$probe_leaf\" in ''|*[!A-Za-z0-9._-]*) fx \"basename output: $probe_leaf\";; esac\n\
                 touch \"$sync/alive-$probe_leaf\" || fx \"touch alive\"\n\
                 cat \"$3\" lakefile.lean lean-toolchain > \"$sync/staged-$$\" || fx \"cat staged\"\n\
                 i=0\n\
                 while :; do\n\
                   alive_matches=0\n\
                   for alive_item in \"$sync\"/alive-*; do\n\
                     [ -e \"$alive_item\" ] || continue\n\
                     alive_matches=$((alive_matches+1))\n\
                   done\n\
                   if [ \"$alive_matches\" -eq 0 ]; then\n\
                     alive_count=0\n\
                   else\n\
                     alive_list=$(ls \"$sync\"/alive-* 2>\"$sync/.ls-alive-err-$$\") || fx \"ls alive\"\n\
                     [ ! -s \"$sync/.ls-alive-err-$$\" ] || fx \"ls alive stderr\"\n\
                     alive_lines=$(printf '%s\\n' \"$alive_list\" | wc -l) || fx \"wc alive\"\n\
                     case \"$alive_lines\" in ''|*[!0-9]*) fx \"wc alive output: $alive_lines\";; esac\n\
                     alive_count=0\n\
                     while IFS= read -r alive_item; do\n\
                       case \"$alive_item\" in \"$sync\"/alive-*) alive_count=$((alive_count+1));; *) fx \"ls alive output: $alive_item\";; esac\n\
                     done <<EOF\n\
$alive_list\n\
EOF\n\
                     [ \"$alive_count\" -eq \"$alive_lines\" ] || fx \"wc alive count mismatch\"\n\
                   fi\n\
                   staged_matches=0\n\
                   for staged_item in \"$sync\"/staged-*; do\n\
                     [ -e \"$staged_item\" ] || continue\n\
                     staged_matches=$((staged_matches+1))\n\
                   done\n\
                   if [ \"$staged_matches\" -eq 0 ]; then\n\
                     staged_count=0\n\
                   else\n\
                     staged_list=$(ls \"$sync\"/staged-* 2>\"$sync/.ls-staged-err-$$\") || fx \"ls staged\"\n\
                     [ ! -s \"$sync/.ls-staged-err-$$\" ] || fx \"ls staged stderr\"\n\
                     staged_lines=$(printf '%s\\n' \"$staged_list\" | wc -l) || fx \"wc staged\"\n\
                     case \"$staged_lines\" in ''|*[!0-9]*) fx \"wc staged output: $staged_lines\";; esac\n\
                     staged_count=0\n\
                     while IFS= read -r staged_item; do\n\
                       case \"$staged_item\" in \"$sync\"/staged-*) staged_count=$((staged_count+1));; *) fx \"ls staged output: $staged_item\";; esac\n\
                     done <<EOF2\n\
$staged_list\n\
EOF2\n\
                     [ \"$staged_count\" -eq \"$staged_lines\" ] || fx \"wc staged count mismatch\"\n\
                   fi\n\
                   [ \"$alive_count\" -lt 2 ] || [ \"$staged_count\" -lt 2 ] || break\n\
                   i=$((i+1)); [ \"$i\" -gt 4000 ] && exit 13; sleep 0.002\n\
                 done\n\
                 sleep 0.05\n\
                 exit 0";
            write_executable(&lake_fixture, lake_script);
            let lake = LeanConfig {
                executable: "lean".into(),
                args: Vec::new(),
                driver: LeanDriver::LakeEnv,
                lake_executable: path_string(&lake_fixture),
                lake_args: Vec::new(),
            };
            let lake_batch = write_bundle_artifacts(
                &test_bundle("overlap"),
                &ArtifactLayout::new(lake_root.join("artifacts")),
                "Overlap",
                &SmtConfig::new(path_string(&lake_fixture)),
                &lake,
            )
            .expect("overlap artifacts");
            let lake_plan = plan_of_kind(&lake_batch, CommandKind::Lean);
            let sources = lake_plan
                .input_files
                .iter()
                .map(|path| fs::read(path).expect("lake source"))
                .collect::<Vec<_>>();
            let first_plan = lake_plan.clone();
            let second_plan = lake_plan.clone();
            let first = std::thread::spawn(move || {
                LocalProcessRunner::new()
                    .with_deadline(Duration::from_secs(5))
                    .run(&first_plan)
            });
            let second = std::thread::spawn(move || {
                LocalProcessRunner::new()
                    .with_deadline(Duration::from_secs(5))
                    .run(&second_plan)
            });
            let first = first.join().expect("first join");
            let second = second.join().expect("second join");
            common::execution::assert_lean_stdout(&first, "", "overlap first control");
            common::execution::assert_trusted_success(&first, "overlap first control");
            common::execution::assert_lean_stdout(&second, "", "overlap second control");
            common::execution::assert_trusted_success(&second, "overlap second control");
            assert_eq!(
                first.status,
                ExecutionStatus::Success,
                "stderr: {}",
                first.stderr
            );
            assert_eq!(
                second.status,
                ExecutionStatus::Success,
                "stderr: {}",
                second.stderr
            );
            let logged = fs::read_to_string(&roots_log).expect("roots log");
            let roots = logged.lines().collect::<Vec<_>>();
            assert_eq!(roots.len(), 2, "both runs must log distinct live roots");
            assert_ne!(roots[0], roots[1]);
            assert!(!Path::new(roots[0]).exists());
            assert!(!Path::new(roots[1]).exists());
            let alive_count = fs::read_dir(&sync_dir)
                .expect("sync dir readable")
                .filter(|entry| {
                    entry
                        .as_ref()
                        .expect("entry")
                        .file_name()
                        .to_string_lossy()
                        .starts_with("alive-")
                })
                .count();
            assert_eq!(
                alive_count, 2,
                "both live roots must synchronize before release"
            );
            let expected_concat = sources.concat();
            let staged_entries = fs::read_dir(&sync_dir)
                .expect("sync dir readable")
                .filter(|entry| {
                    entry
                        .as_ref()
                        .expect("entry")
                        .file_name()
                        .to_string_lossy()
                        .starts_with("staged-")
                })
                .map(|entry| entry.expect("entry").path())
                .collect::<Vec<_>>();
            assert_eq!(
                staged_entries.len(),
                2,
                "both staged trees must be observed"
            );
            for staged in staged_entries {
                assert_eq!(
                    fs::read(&staged).expect("staged record"),
                    expected_concat,
                    "staged bytes must match all three bound source inputs"
                );
            }
            for (path, source) in lake_plan.input_files.iter().zip(&sources) {
                assert_eq!(&fs::read(path).expect("lake source preserved"), source);
            }
            assert_clean("overlapping lake");
        }
        other => panic!("unknown isolated scenario: {other}"),
    }
}
