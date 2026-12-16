// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(all(feature = "std", unix))]

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

use karpal_verify::{
    CommandKind, ExecutionStatus, InvocationPlan, LocalProcessRunner, VerifierRunner,
};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("karpal-verify-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir should be created");
    dir
}

#[test]
fn a_hanging_process_is_killed_at_the_deadline() {
    let dir = temp_dir("deadline");
    let pid_file = dir.join("pid");
    let script = format!("echo $$ > '{}'\nsleep 30\n", pid_file.display());
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: "/bin/sh".into(),
        args: vec!["-c".into(), script],
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        statement_digest: None,
        artifact_digest: None,
        theorem_digests: Vec::new(),
    };
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_secs(1))
        .run(&plan);
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "deadline run took too long: {elapsed:?}"
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert!(
        result.stderr.contains("deadline exceeded after 1s"),
        "unexpected stderr: {}",
        result.stderr
    );

    let pid = fs::read_to_string(&pid_file).expect("child pid should be recorded");
    let pid = pid.trim();
    let status = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("kill -0 {pid}"))
        .status()
        .expect("kill -0 should run");
    assert!(!status.success(), "child process {pid} should be gone");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_version_probe_runs_in_the_plan_directory() {
    let dir = temp_dir("probe-cwd");
    let tool = dir.join("tool");
    fs::write(&tool, "#!/bin/sh\nprintf 'v1\\n'\n").expect("tool should be written");
    let mut permissions = fs::metadata(&tool)
        .expect("tool metadata should be readable")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&tool, permissions).expect("tool should be executable");

    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: "./tool".into(),
        args: Vec::new(),
        working_directory: Some(dir.to_str().expect("temp path is UTF-8").to_string()),
        input_files: Vec::new(),
        obligation_id: None,
        statement_digest: None,
        artifact_digest: None,
        theorem_digests: Vec::new(),
    };
    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.backend_version.as_deref(), Some("v1"));

    let empty = temp_dir("probe-cwd-empty");
    let mut missing_plan = plan.clone();
    missing_plan.working_directory = Some(empty.to_str().expect("temp path is UTF-8").to_string());
    let missing = LocalProcessRunner::new().run(&missing_plan);
    assert_eq!(missing.backend_version, None);

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&empty);
}
