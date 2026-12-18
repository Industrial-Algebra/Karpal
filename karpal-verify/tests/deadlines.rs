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
    CommandKind, ExecutionStatus, InvocationPlan, LocalProcessRunner, OUTPUT_CAP, VerifierRunner,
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
        binding: None,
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
    fs::write(
        &tool,
        "#!/bin/sh\nif [ -e probe-sentinel ]; then printf 'v1\\n'; else exit 1; fi\n",
    )
    .expect("tool should be written");
    fs::write(dir.join("probe-sentinel"), b"present").expect("sentinel should be written");
    let mut permissions = fs::metadata(&tool)
        .expect("tool metadata should be readable")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&tool, permissions).expect("tool should be executable");

    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("temp path is UTF-8").to_string(),
        args: Vec::new(),
        working_directory: Some(dir.to_str().expect("temp path is UTF-8").to_string()),
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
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
        executable: tool.to_str().expect("temp path is UTF-8").to_string(),
        args: Vec::new(),
        working_directory: Some(dir.to_str().expect("temp path is UTF-8").to_string()),
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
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

#[cfg(unix)]
fn write_tool(dir: &std::path::Path, body: &str) {
    let tool = dir.join("tool");
    fs::write(&tool, format!("#!/bin/sh\n{body}\n")).expect("tool should be written");
    let mut permissions = fs::metadata(&tool)
        .expect("tool metadata should be readable")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&tool, permissions).expect("tool should be executable");
}

#[cfg(unix)]
fn tool_plan(dir: &std::path::Path) -> InvocationPlan {
    InvocationPlan {
        kind: CommandKind::Smt,
        executable: dir
            .join("tool")
            .to_str()
            .expect("tool path is UTF-8")
            .to_string(),
        args: Vec::new(),
        working_directory: Some(dir.to_str().expect("temp path is UTF-8").to_string()),
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
    }
}

#[cfg(unix)]
#[test]
fn the_deadline_covers_a_sleeping_version_probe() {
    let dir = temp_dir("deadline-probe");
    write_tool(
        &dir,
        "case \"$1\" in --version|-version) sleep 1.2;; esac\necho unsat",
    );
    let plan = tool_plan(&dir);
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(300))
        .run(&plan);
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "the probe must draw on the same deadline: {elapsed:?}"
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
    assert_eq!(result.exit_code, None);
    assert!(
        result.stderr.ends_with("deadline exceeded after 300ms"),
        "unexpected stderr: {}",
        result.stderr
    );
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_deadline_covers_output_collection() {
    let dir = temp_dir("deadline-pipe");
    write_tool(
        &dir,
        "if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then echo fixture; exit 0; fi\necho unsat\n(sleep 1.5) &\nexit 0",
    );
    let plan = tool_plan(&dir);
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(300))
        .run(&plan);
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "output collection must draw on the deadline: {elapsed:?}"
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
    assert_eq!(result.exit_code, None);
    assert!(
        result.stderr.ends_with("deadline exceeded after 300ms"),
        "unexpected stderr: {}",
        result.stderr
    );
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_large_output_does_not_stall_a_successful_run() {
    let dir = temp_dir("deadline-volume");
    write_tool(
        &dir,
        "if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then echo fixture; exit 0; fi\nhead -c 2097152 /dev/zero | tr '\\0' ' '\necho unsat",
    );
    let plan = tool_plan(&dir);
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_secs(1))
        .run(&plan);
    assert_eq!(result.exit_code, Some(0), "stderr: {}", result.stderr);
    assert!(
        result.stdout.len() >= 2_097_152,
        "stdout len was {}",
        result.stdout.len()
    );
    assert!(!result.output_truncated);
    assert!(
        !result.stderr.contains("deadline exceeded"),
        "unexpected stderr: {}",
        result.stderr
    );
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn output_beyond_the_cap_is_drained_and_reported_truncated() {
    let dir = temp_dir("deadline-cap");
    let bytes = OUTPUT_CAP + 1024 * 1024;
    write_tool(
        &dir,
        &format!(
            "if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then echo fixture; exit 0; fi\nhead -c {bytes} /dev/zero | tr '\\0' ' '"
        ),
    );
    let plan = tool_plan(&dir);
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_secs(1))
        .run(&plan);
    assert_eq!(result.exit_code, Some(0), "stderr: {}", result.stderr);
    assert!(result.output_truncated);
    assert!(
        result.stdout.len() <= OUTPUT_CAP,
        "stdout len was {}",
        result.stdout.len()
    );
    assert!(
        !result.stderr.contains("deadline exceeded"),
        "unexpected stderr: {}",
        result.stderr
    );
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn subsecond_deadlines_are_reported_accurately() {
    for (deadline, expected) in [
        (Duration::from_millis(300), "deadline exceeded after 300ms"),
        (Duration::from_millis(1500), "deadline exceeded after 1.5s"),
        (Duration::from_secs(1), "deadline exceeded after 1s"),
    ] {
        let dir = temp_dir(&format!("deadline-text-{}", deadline.as_millis()));
        write_tool(
            &dir,
            "if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then echo fixture; exit 0; fi\nsleep 2\necho unsat",
        );
        let plan = tool_plan(&dir);
        let result = LocalProcessRunner::new().with_deadline(deadline).run(&plan);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert!(
            result.stderr.ends_with(expected),
            "deadline {deadline:?}: unexpected stderr: {}",
            result.stderr
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(unix)]
#[test]
fn strict_transcript_failures_do_not_bypass_deadline_precedence() {
    let dir = temp_dir("deadline-strict");
    write_tool(
        &dir,
        "if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then echo fixture; exit 0; fi\nprintf '%s\\n' '[{\"severity\":\"error\",\"message\":\"failed\"}]'\nexit 0",
    );
    let plan = InvocationPlan {
        kind: CommandKind::Lean,
        executable: dir
            .join("tool")
            .to_str()
            .expect("tool path is UTF-8")
            .to_string(),
        args: Vec::new(),
        working_directory: Some(dir.to_str().expect("temp path is UTF-8").to_string()),
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
    };
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_secs(2))
        .run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
    assert!(
        !result.stderr.contains("deadline exceeded"),
        "unexpected stderr: {}",
        result.stderr
    );
    assert_eq!(
        result
            .lean_output
            .as_ref()
            .expect("parsed lean output")
            .malformed_count(),
        1
    );

    let expired_dir = temp_dir("deadline-strict-expired");
    write_tool(
        &expired_dir,
        "if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then echo fixture; exit 0; fi\nprintf '%s\\n' '[{\"severity\":\"error\",\"message\":\"failed\"}]'\nsleep 2\nexit 0",
    );
    let expired_plan = InvocationPlan {
        kind: CommandKind::Lean,
        executable: expired_dir
            .join("tool")
            .to_str()
            .expect("tool path is UTF-8")
            .to_string(),
        args: Vec::new(),
        working_directory: Some(
            expired_dir
                .to_str()
                .expect("temp path is UTF-8")
                .to_string(),
        ),
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
    };
    let expired = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(300))
        .run(&expired_plan);
    assert_eq!(expired.status, ExecutionStatus::Failure);
    assert!(!expired.is_trusted_success());
    assert_eq!(expired.exit_code, None);
    assert!(
        expired.stderr.ends_with("deadline exceeded after 300ms"),
        "unexpected stderr: {}",
        expired.stderr
    );
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&expired_dir);
}
