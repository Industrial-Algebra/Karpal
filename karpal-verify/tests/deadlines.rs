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
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    process::Command,
    time::{Duration, Instant},
};

use karpal_verify::{
    CommandKind, ExecutionStatus, InvocationPlan, LocalProcessRunner, OUTPUT_CAP, VerifierRunner,
};

fn temp_dir(name: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("deadlines", |id| {
        let base = format!("karpal-verify-{name}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[test]
fn a_hanging_process_is_killed_at_the_deadline() {
    let dir = temp_dir("deadline");
    let pid_file = dir.join("pid");
    // Observational exception 1 (termination mid-hold): the runner kills the
    // child at the deadline (`src/runner.rs:2078-2095`, `2100-2118`), so the
    // post-hold exit is not observable through the runner (see module note).
    let script = "echo $$ > \"$1\"\nsleep 30\n".to_string();
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: "/bin/sh".into(),
        args: vec![
            "-c".into(),
            script,
            "sh".into(),
            pid_file.to_str().expect("pid path is UTF-8").to_string(),
        ],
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
    assert_eq!(result.stdout, "");
    assert_eq!(result.stderr, "deadline exceeded after 1s");

    let pid = fs::read_to_string(&pid_file).expect("child pid should be recorded");
    let pid = pid.trim();
    let status = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("kill -0 {pid}"))
        .status()
        .expect("kill -0 should run");
    assert!(!status.success(), "child process {pid} should be gone");
}

#[test]
fn the_version_probe_runs_in_the_plan_directory() {
    let dir = temp_dir("probe-cwd");
    let tool = dir.join("tool");
    fs::write(
        &tool,
        "#!/bin/sh\nfx() { echo \"fixture-failure: $1\" >&2; exit 97; }\nif [ -e probe-sentinel ]; then printf 'v1\\n' || fx printf; else exit 1; fi\n",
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
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "v1\n",
        "probe cwd control",
    );
    assert_eq!(result.backend_version.as_deref(), Some("v1"));

    let empty = temp_dir("probe-cwd-empty");
    let mut missing_plan = plan.clone();
    missing_plan.working_directory = Some(empty.to_str().expect("temp path is UTF-8").to_string());
    let missing = LocalProcessRunner::new().run(&missing_plan);
    common::execution::assert_process_failure(
        &missing,
        1,
        "",
        ExecutionStatus::Failure,
        "probe cwd missing sentinel control",
    );
    assert_eq!(missing.backend_version, None);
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

    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "v1\n",
        "busy executable probe control",
    );
    assert_eq!(
        result.backend_version.as_deref(),
        Some("v1"),
        "the probe must not report a busy executable as versionless"
    );
    assert_eq!(result.exit_code, Some(0), "stderr: {}", result.stderr);
    assert!(
        elapsed >= Duration::from_millis(300),
        "the run finished in {elapsed:?}, before the holder released the file"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the busy wait must stay bounded: {elapsed:?}"
    );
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
fn write_guarded_probe(
    dir: &std::path::Path,
    identity: &str,
    main_body: Vec<common::sh::Statement>,
) -> std::path::PathBuf {
    use common::sh::{FixtureKind, Predicate, Statement, Value};
    let evidence = dir.join("evidence");
    fs::create_dir_all(&evidence).expect("evidence dir should be created");
    let tool = dir.join("tool");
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
    common::sh::write_fixture(&tool, FixtureKind::Probe, identity, &evidence, &statements);
    tool
}

#[cfg(unix)]
fn assert_probe_evidence(
    dir: &std::path::Path,
    identity: &str,
    result: &karpal_verify::ExecutionResult,
) {
    let evidence = dir.join("evidence");
    assert_eq!(result.backend_version.as_deref(), Some("fixture 1"));
    assert_eq!(
        common::sh::attempt_records(&evidence).expect("attempt records"),
        vec![format!(
            "attempt: {identity} ordinal=1 label=probe --version"
        )]
    );
    assert!(
        !evidence.join("fixture-failures.log").exists(),
        "probe must leave no failure record"
    );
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
    // Observational exception 4 (discarded probe streams): the probe's stderr
    // is `Stdio::null()` and its stdout is dropped on deadline expiry
    // (`src/runner.rs:4238`, `4250-4263`, `4274-4276`), so a post-hold probe
    // exit is not observable through the runner (see module note).
    write_tool(
        &dir,
        "case \"$1\" in --version|-version) sleep 1.2;; esac\necho unsat",
    );
    let plan = tool_plan(&dir);
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(600))
        .run(&plan);
    let elapsed = started.elapsed();
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert_eq!(result.stderr, "deadline exceeded after 600ms");
    assert!(
        elapsed >= Duration::from_millis(600),
        "the probe must draw on the same deadline: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(2),
        "the probe deadline must stay bounded: {elapsed:?}"
    );
}

#[cfg(unix)]
#[test]
fn the_deadline_covers_output_collection() {
    let dir = temp_dir("deadline-pipe");
    // Observational exception 3 (pipe expiry): the main script exits while the
    // background descendant keeps the pipes open until the deadline, and
    // `stdout_capture.wait`/`stderr_capture.wait` expiry
    // (`src/runner.rs:2144-2161`) reports deadline failure with `exit_code:
    // None`; the main exit status is not observable through the runner (see
    // module note).
    write_tool(
        &dir,
        "if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then echo fixture; exit 0; fi\necho unsat\n(sleep 4) &\nexit 0",
    );
    let plan = tool_plan(&dir);
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_secs(1))
        .run(&plan);
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(2),
        "output collection must draw on the deadline: {elapsed:?}"
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "unsat\n");
    assert_eq!(result.stderr, "deadline exceeded after 1s");
}

#[cfg(unix)]
#[test]
fn a_large_output_does_not_stall_a_successful_run() {
    let dir = temp_dir("deadline-volume");
    use common::sh::{CommandInvocation, CommandName, Device, Predicate, Statement, Value};
    let evidence = dir.join("evidence");
    let zeros = evidence.join("zeros");
    let size = 2_097_152u64;
    write_guarded_probe(
        &dir,
        "deadlines-tool",
        vec![
            Statement::Run(
                CommandInvocation::new(CommandName::Head)
                    .lit("-c")
                    .lit(size.to_string())
                    .device(Device::DevZero)
                    .stdout(&zeros),
            ),
            Statement::Assert {
                predicate: Predicate::FileByteCount {
                    path: zeros.clone(),
                    count: size,
                },
                message: "head byte count mismatch".into(),
            },
            Statement::Run(
                CommandInvocation::new(CommandName::Tr)
                    .lit("\\0")
                    .lit(" ")
                    .stdin(&zeros),
            ),
            Statement::Emit {
                value: Value::Lit("unsat\n".into()),
                newline: false,
                stderr: false,
            },
        ],
    );
    let plan = tool_plan(&dir);
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_secs(1))
        .run(&plan);
    let expected = format!("{}unsat\n", " ".repeat(2_097_152));
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        &expected,
        "large output control",
    );
    assert!(!result.output_truncated);
    let produced = fs::read(&zeros).expect("zeros exact bytes readable");
    assert_eq!(produced.len() as u64, size, "zeros exact length");
    assert!(produced.iter().all(|b| *b == 0), "zeros exact bytes");
    assert_probe_evidence(&dir, "deadlines-tool", &result);
}

#[cfg(unix)]
#[test]
fn output_beyond_the_cap_is_drained_and_reported_truncated() {
    let dir = temp_dir("deadline-cap");
    use common::sh::{CommandInvocation, CommandName, Device, Predicate, Statement};
    let bytes = (OUTPUT_CAP + 1024 * 1024) as u64;
    let evidence = dir.join("evidence");
    let zeros = evidence.join("zeros");
    write_guarded_probe(
        &dir,
        "deadlines-tool",
        vec![
            Statement::Run(
                CommandInvocation::new(CommandName::Head)
                    .lit("-c")
                    .lit(bytes.to_string())
                    .device(Device::DevZero)
                    .stdout(&zeros),
            ),
            Statement::Assert {
                predicate: Predicate::FileByteCount {
                    path: zeros.clone(),
                    count: bytes,
                },
                message: "head byte count mismatch".into(),
            },
            Statement::Run(
                CommandInvocation::new(CommandName::Tr)
                    .lit("\\0")
                    .lit(" ")
                    .stdin(&zeros),
            ),
        ],
    );
    let plan = tool_plan(&dir);
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_secs(1))
        .run(&plan);
    let expected = " ".repeat(OUTPUT_CAP);
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        &expected,
        "output cap control",
    );
    assert!(result.output_truncated);
    let produced = fs::read(&zeros).expect("zeros exact bytes readable");
    assert_eq!(produced.len() as u64, bytes, "zeros exact length");
    assert!(produced.iter().all(|b| *b == 0), "zeros exact bytes");
    assert!(
        result.stdout.len() <= OUTPUT_CAP,
        "stdout len was {}",
        result.stdout.len()
    );
    assert_probe_evidence(&dir, "deadlines-tool", &result);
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
        // Observational exception 2 (late observation): the subsecond budget
        // is the value under test, and a process that exits on its own inside
        // the last polling interval before the deadline is reported as a
        // deadline failure with `exit_code: None` (`src/runner.rs:2076-2096`,
        // poll step `2120`); the post-hold/exit status is not observable
        // through the runner (see module note and the 300 ms documented limit).
        write_tool(
            &dir,
            "if [ \"$1\" = \"--version\" ] || [ \"$1\" = \"-version\" ]; then echo fixture; exit 0; fi\nsleep 2\necho unsat",
        );
        let plan = tool_plan(&dir);
        let result = LocalProcessRunner::new().with_deadline(deadline).run(&plan);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert!(!result.is_trusted_success());
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(result.stderr, expected);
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
    common::execution::assert_lean(
        &result,
        "[{\"severity\":\"error\",\"message\":\"failed\"}]\n",
        "",
        "strict deadline transcript control",
    );
    assert!(!result.is_trusted_success());
    assert_eq!(
        result
            .lean_output
            .as_ref()
            .expect("parsed lean output")
            .malformed_count(),
        1
    );

    let expired_dir = temp_dir("deadline-strict-expired");
    // Observational exception 1 (termination mid-hold): the runner kills the
    // child at the deadline (`src/runner.rs:2078-2095`, `2100-2118`), so the
    // post-hold exit is not observable through the runner (see module note).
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
    let expired_started = Instant::now();
    let expired = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(600))
        .run(&expired_plan);
    let expired_elapsed = expired_started.elapsed();
    assert_eq!(expired.status, ExecutionStatus::Failure);
    assert!(!expired.is_trusted_success());
    assert_eq!(expired.exit_code, None);
    assert_eq!(
        expired.stdout,
        "[{\"severity\":\"error\",\"message\":\"failed\"}]\n"
    );
    assert_eq!(expired.stderr, "deadline exceeded after 600ms");
    assert!(
        expired_elapsed >= Duration::from_millis(600),
        "expired transcript must draw on the deadline: {expired_elapsed:?}"
    );
}
