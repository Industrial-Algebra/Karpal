// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(all(feature = "std", unix))]

use std::{
    fs,
    io::Write,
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

/// A freshly written executable is `ETXTBSY` for as long as any process holds
/// a write descriptor on it — including a descriptor copied into an unrelated
/// child by a concurrent `spawn` in another thread. The probe must wait that
/// window out rather than report no version. The holder child below copies the
/// descriptor table at `fork` and delays its `execve` for 300 ms, so the file
/// is busy for a known, deterministic interval.
#[test]
fn the_version_probe_waits_out_a_busy_executable() {
    use std::io::Read;
    use std::os::unix::process::CommandExt;

    let dir = temp_dir("probe-busy");
    let tool = dir.join("tool");
    let mut file = fs::File::create(&tool).expect("tool should be created");
    file.write_all(b"#!/bin/sh\nprintf 'v1\\n'\n")
        .expect("tool should be written");
    let mut permissions = fs::metadata(&tool)
        .expect("tool metadata should be readable")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&tool, permissions).expect("tool should be executable");

    // The holder is spawned from its own thread: `spawn` suspends only the
    // thread that calls it until the child execs, and this thread must stay
    // free to close the write descriptor and run the plan meanwhile. The
    // child signals once it has forked (so the descriptor table is already
    // copied), then spins until its `execve`.
    let (mut forked_rx, mut forked_tx) = std::io::pipe().expect("pipe should be created");
    let holder_thread = std::thread::spawn(move || {
        // SAFETY: between `fork` and `execve` the closure performs one
        // `write` syscall and otherwise only reads the clock — no allocation,
        // no locks, no other I/O.
        unsafe {
            Command::new("/bin/sh")
                .arg("-c")
                .arg("true")
                .pre_exec(move || {
                    forked_tx.write_all(&[1])?;
                    let exec_at = Instant::now() + Duration::from_millis(300);
                    while Instant::now() < exec_at {
                        std::hint::spin_loop();
                    }
                    Ok(())
                })
                .spawn()
        }
        .expect("holder should spawn")
    });
    let mut signal = [0u8; 1];
    forked_rx
        .read_exact(&mut signal)
        .expect("the holder should report its fork");
    // The write descriptor is now kept alive only by the holder's copy of the
    // descriptor table, which lives until its `execve`.
    drop(file);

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
    let started = Instant::now();
    let result = LocalProcessRunner::new().run(&plan);
    let elapsed = started.elapsed();
    let mut holder = holder_thread
        .join()
        .expect("holder thread should not panic");
    let _ = holder.wait();

    assert_eq!(
        result.backend_version.as_deref(),
        Some("v1"),
        "the probe must not report a busy executable as versionless"
    );
    // The main execution ran the script itself: exit 0 and nothing on stderr
    // (`v1` is not an SMT response, so the status is not asserted here).
    assert_eq!(result.exit_code, Some(0), "stderr: {}", result.stderr);
    assert!(
        elapsed >= Duration::from_millis(300),
        "the run finished in {elapsed:?}, before the holder released the file"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the busy wait must stay bounded: {elapsed:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}
