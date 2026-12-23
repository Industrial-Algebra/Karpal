// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(all(feature = "std", unix))]

mod common;
#[path = "common/sh.rs"]
mod sh;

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
    ffi::OsString,
    fs,
    os::unix::{ffi::OsStringExt, fs::PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

use karpal_verify::{
    ArtifactLayout, CommandKind, ExecutionStatus, InvocationPlan, LeanConfig, LocalProcessRunner,
    Obligation, ObligationBundle, Origin, SmtConfig, Sort, VerifierRunner, write_bundle_artifacts,
};

use common::execution::{SMT_UNSAT, assert_lean, assert_smt};

static TMP_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    TMP_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct TmpEnv {
    previous: Option<OsString>,
}

impl TmpEnv {
    fn set(path: &Path) -> Self {
        let previous = std::env::var_os("TMPDIR");
        // SAFETY: every test in this binary holds `TMP_LOCK` while TMPDIR is
        // set, and restores the previous value before releasing it.
        unsafe { std::env::set_var("TMPDIR", path) };
        Self { previous }
    }
}

impl Drop for TmpEnv {
    fn drop(&mut self) {
        // SAFETY: see `TmpEnv::set`.
        unsafe {
            match &self.previous {
                Some(value) => std::env::set_var("TMPDIR", value),
                None => std::env::remove_var("TMPDIR"),
            }
        }
    }
}

fn test_root(name: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("snapshots", |id| {
        let base = format!("karpal-verify-u21-{name}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[test]
fn fixture_root_preserves_preexisting_sentinel() {
    let _lock = lock();
    if std::env::var_os("KARPAL_FIXTURE_SENTINEL_CHILD").is_some() {
        let label = std::env::var("KARPAL_FIXTURE_SENTINEL_LABEL").expect("sentinel child label");
        let root = test_root(&label);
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
        "karpal-verify-u21-sentinel-$$",
    );
}

#[test]
fn fixture_root_claims_and_cleans_owned_root() {
    let _lock = lock();
    let root = test_root("control");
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

fn unbound_plan(executable: &Path, args: Vec<String>, input_files: Vec<String>) -> InvocationPlan {
    InvocationPlan {
        kind: CommandKind::Smt,
        executable: executable
            .to_str()
            .expect("fixture path should be UTF-8")
            .to_string(),
        args,
        working_directory: None,
        input_files,
        obligation_id: None,
        binding: None,
    }
}

fn bound_smt_plan(root: &Path, tool: &Path) -> InvocationPlan {
    let origin = Origin::new("karpal-verify", "u21");
    let obligation = Obligation::associativity("law", origin.clone(), Sort::Int, "combine");
    let bundle = ObligationBundle::new("u21", origin).with(obligation);
    let layout = ArtifactLayout::new(root.join("artifacts"));
    let tool = tool.to_str().expect("fixture path should be UTF-8");
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "U21",
        &SmtConfig::new(tool),
        &LeanConfig::new(tool),
    )
    .expect("bound artifacts should be written");
    batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone()
}

fn non_utf8_dir(parent: &Path) -> PathBuf {
    let mut bytes = parent.as_os_str().to_os_string().into_vec();
    bytes.push(b'/');
    bytes.extend_from_slice(b"tmp-\xff");
    let path = PathBuf::from(OsString::from_vec(bytes));
    fs::create_dir_all(&path).expect("non-UTF-8 directory should be created");
    path
}

fn directory_is_empty(path: &Path) -> bool {
    fs::read_dir(path)
        .expect("directory should be readable")
        .next()
        .is_none()
}

#[test]
fn every_invocation_owns_a_unique_snapshot() {
    let _lock = lock();
    let root = test_root("unique-snapshot");
    let snapshot_dir = root.join("snapshots");
    fs::create_dir_all(&snapshot_dir).expect("snapshot directory should be created");
    let _env = TmpEnv::set(&snapshot_dir);
    let markers = root.join("markers");
    fs::create_dir_all(&markers).expect("marker directory should be created");
    let fixture = root.join("fixture.sh");
    let body = r#"case "$1" in --version|-version) printf 'fixture\n'; exit 0;; esac
fixture_root=${0%/*}; if [ "$fixture_root" = "$0" ]; then fixture_root=.; fi; [ -n "$fixture_root" ] && [ -d "$fixture_root" ] || exit 43
markers="$fixture_root/markers"
label="$1"
snapshot="$2"
printf '%s\n' "$@" > "$markers/argv-$label"
touch "$markers/started-$label" || exit $?
i=0
while [ ! -e "$markers/started-a" ] || [ ! -e "$markers/started-b" ]; do
  i=$((i+1))
  if [ "$i" -gt 2000 ]; then exit 9; fi
  sleep 0.002
done
other=a
if [ "$label" = "a" ]; then other=b; fi
other_snapshot=$(sed -n '2p' "$markers/argv-$other") || exit $?
if [ -f "$snapshot" ] && [ -f "$other_snapshot" ]; then
  touch "$markers/alive-$label" || exit $?
fi
printf 'unsat\n'
"#;
    write_executable(&fixture, body);
    let input = root.join("data.smt2");
    fs::write(&input, "identical bytes\n").expect("input should be written");
    let input_path = input.to_str().expect("input path is UTF-8").to_string();

    let plan_a = unbound_plan(
        &fixture,
        vec!["a".into(), input_path.clone()],
        vec![input_path.clone()],
    );
    let plan_b = unbound_plan(
        &fixture,
        vec!["b".into(), input_path.clone()],
        vec![input_path.clone()],
    );
    let thread_a = std::thread::spawn(move || {
        LocalProcessRunner::new()
            .with_deadline(Duration::from_secs(5))
            .run(&plan_a)
    });
    let start_deadline = Instant::now() + Duration::from_secs(5);
    while !markers.join("started-a").exists() {
        assert!(
            Instant::now() < start_deadline,
            "first fixture did not start"
        );
        std::thread::yield_now();
    }
    let thread_b = std::thread::spawn(move || {
        LocalProcessRunner::new()
            .with_deadline(Duration::from_secs(5))
            .run(&plan_b)
    });
    let result_a = thread_a.join().expect("thread a should join");
    let result_b = thread_b.join().expect("thread b should join");
    assert_smt(
        &result_a,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "unique snapshot control a",
    );
    assert_smt(
        &result_b,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "unique snapshot control b",
    );

    let argv_a = fs::read_to_string(markers.join("argv-a")).expect("argv-a should be recorded");
    let argv_b = fs::read_to_string(markers.join("argv-b")).expect("argv-b should be recorded");
    let snapshot_a = argv_a
        .lines()
        .nth(1)
        .expect("argv-a should record the snapshot path")
        .to_string();
    let snapshot_b = argv_b
        .lines()
        .nth(1)
        .expect("argv-b should record the snapshot path")
        .to_string();
    assert_ne!(snapshot_a, snapshot_b);
    assert!(
        markers.join("alive-a").exists() && markers.join("alive-b").exists(),
        "both snapshots must have existed while both fixtures were running"
    );
    assert!(!Path::new(&snapshot_a).exists());
    assert!(!Path::new(&snapshot_b).exists());
}

#[test]
fn a_snapshot_is_removed_on_every_exit_path() {
    let _lock = lock();
    let root = test_root("snapshot-exit-paths");
    let fixture = root.join("tool");
    write_executable(&fixture, "printf 'unsat\\n'");
    let input = root.join("input.smt2");
    fs::write(&input, "input bytes\n").expect("input should be written");
    let input_path = input.to_str().expect("input path is UTF-8").to_string();

    {
        let tmp = root.join("tmp");
        fs::create_dir_all(&tmp).expect("tmp directory should be created");
        let _env = TmpEnv::set(&tmp);

        // Unbound plan with no argument naming the checked input: the snapshot
        // already exists when the rewrite refuses.
        let plan = unbound_plan(
            &fixture,
            vec!["does-not-name-the-input".into()],
            vec![input_path.clone()],
        );
        let result = LocalProcessRunner::new().run(&plan);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(result.stderr, "plan does not pass its input file");
        assert!(
            directory_is_empty(&tmp),
            "snapshot leaked after rewrite refusal"
        );

        // Bound plan with the input not last.
        let mut plan = bound_smt_plan(&root, &fixture);
        plan.args.push("trailing".into());
        let result = LocalProcessRunner::new().run(&plan);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(result.stderr, "the input is not the last argument");
        assert!(
            directory_is_empty(&tmp),
            "snapshot leaked after input-not-last refusal"
        );

        // Ambiguous extra argument naming the input.
        let mut plan = bound_smt_plan(&root, &fixture);
        let bound_input = plan.input_files[0].clone();
        plan.args = vec![bound_input.clone(), bound_input];
        let result = LocalProcessRunner::new().run(&plan);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(
            result.stderr,
            "ambiguous input: argument 0 also names the checked input"
        );
        assert!(
            directory_is_empty(&tmp),
            "snapshot leaked after ambiguous-input refusal"
        );
    }

    let bad = non_utf8_dir(&root);
    {
        let _env = TmpEnv::set(&bad);
        let plan = unbound_plan(&fixture, vec![input_path.clone()], vec![input_path.clone()]);
        let result = LocalProcessRunner::new().run(&plan);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(result.stderr, "snapshot path is not valid UTF-8");
        assert!(
            directory_is_empty(&bad),
            "snapshot leaked after non-UTF-8 refusal"
        );
    }
}

const PROC_STAT_TEMPLATE: &str = "/proc/$main/stat";

fn procfs_process_state_observable() -> bool {
    let self_stat = PROC_STAT_TEMPLATE.replace("$main", "self");
    let Ok(contents) = fs::read_to_string(self_stat) else {
        return false;
    };
    let Some((_, rest)) = contents
        .lines()
        .next()
        .and_then(|line| line.rsplit_once(')'))
    else {
        return false;
    };
    rest.split_whitespace().next().is_some()
}

/// Observational limit (capture race): output written by the fixture
/// immediately before the process is stopped may not be captured, because
/// SIGSTOP suspends the capture threads along with the runner and the deadline
/// path samples the buffers without waiting. A change to that output is missed
/// under pinned concurrent load (16 of 60 in the spec reviewer's measurement)
/// and noticed unpinned (60 of 60) and serial (24 of 24). A settling delay was
/// tried and removed because it could stop the test binary indefinitely and
/// then pass; a real fix needs confirmed suspension before the fixture
/// completes plus a bounded independent resume safeguard, which is deferred.
/// This limit is not claimed to be unreachable or harmless.
#[test]
fn completion_observed_after_the_deadline_is_a_failure() {
    let _lock = lock();
    if !procfs_process_state_observable() {
        println!(
            "completion_observed_after_the_deadline_is_a_failure skipped: procfs process-state observation is unavailable"
        );
        return;
    }
    let root = test_root("late-completion");
    let fixture = root.join("tool");
    let witness = root.join("completion-witness");
    // Observational exception 2 (late observation): the script stops the
    // runner, exits on its own after the deadline, and the runner observes the
    // exit only after `Instant::now() >= deadline_at` (`src/runner.rs:2076-2096`),
    // reporting a deadline failure with `exit_code: None`; the exit status is
    // not observable through the runner (see module note). The watcher needs
    // procfs process-state observation to resume the runner only after this
    // shell has exited, so the test skips with a printed note when that
    // facility is unavailable. The completion witness written immediately
    // before the final exit proves the result was not reached by terminating a
    // running child at the deadline. The 600 ms budget is a measured
    // improvement, not a guarantee; the polling-margin limitation (phenomenon
    // 2) applies to every budget.
    write_executable(
        &fixture,
        &format!(
            r#"case "$1" in --version|-version) printf 'fixture\n'; exit 0;; esac
target="$PPID"
main="$$"
exec 1>&- 2>&-
(
  while [ -r "{proc_stat}" ]; do
    read -r _ _ state _ < "{proc_stat}" 2>/dev/null || break
    [ "$state" = "Z" ] && break
  done
  kill -CONT "$target"
) &
kill -STOP "$target"
sleep 1.2
printf 'completed\n' > "$1"
exit 0"#,
            proc_stat = PROC_STAT_TEMPLATE,
        ),
    );
    let plan = unbound_plan(
        &fixture,
        vec![
            witness
                .to_str()
                .expect("witness path should be UTF-8")
                .to_string(),
        ],
        Vec::new(),
    );
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(600))
        .run(&plan);
    let elapsed = started.elapsed();
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stderr, "deadline exceeded after 600ms");
    assert_eq!(result.stdout, "");
    assert!(!result.is_trusted_success());
    assert!(
        elapsed >= Duration::from_millis(600),
        "the child must complete after the deadline: {elapsed:?}"
    );
    assert!(
        witness.is_file(),
        "the child must have completed and written its witness before exit"
    );
    assert_eq!(
        fs::read_to_string(&witness).expect("completion witness should be readable"),
        "completed\n",
        "the completion witness must come from the script's final exit path"
    );
}

#[test]
fn a_fifo_input_is_refused_without_waiting() {
    let _lock = lock();
    let root = test_root("fifo-input");
    let fifo = root.join("input.fifo");
    let status = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo should run");
    assert!(status.success());
    let fifo_string = fifo.to_str().expect("fifo path is UTF-8").to_string();
    let writer_path = fifo.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&writer_path)
            .expect("FIFO writer should open");
        std::io::Write::write_all(&mut file, b"true").expect("FIFO writer should write");
    });
    let plan = InvocationPlan::smt(&SmtConfig::new("/bin/true"), &fifo)
        .expect("fifo plan should construct");
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(20))
        .run(&plan);
    let elapsed = started.elapsed();
    writer.join().expect("FIFO writer thread should join");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert_eq!(
        result.stderr,
        format!("input is not a regular file: {fifo_string}")
    );
    assert_eq!(result.artifact_digest_at_execution, None);
    assert!(
        elapsed < Duration::from_millis(100),
        "the FIFO must be refused without opening: {elapsed:?}"
    );
}

#[test]
fn a_directory_input_is_refused_without_waiting() {
    let _lock = lock();
    let root = test_root("directory-input");
    let directory = root.join("input-dir");
    fs::create_dir_all(&directory).expect("input directory should be created");
    let directory_string = directory
        .to_str()
        .expect("directory path is UTF-8")
        .to_string();
    let plan = InvocationPlan::smt(&SmtConfig::new("/bin/true"), &directory)
        .expect("directory plan should construct");
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(20))
        .run(&plan);
    let elapsed = started.elapsed();
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert_eq!(
        result.stderr,
        format!("input is not a regular file: {directory_string}")
    );
    assert_eq!(result.artifact_digest_at_execution, None);
    assert!(
        elapsed < Duration::from_millis(100),
        "the directory must be refused without opening: {elapsed:?}"
    );
}

#[test]
fn a_representable_deadline_does_not_panic() {
    let _lock = lock();
    let root = test_root("deadline-overflow");
    let fixture = root.join("tool");
    write_executable(&fixture, "printf 'unsat\\n'");
    let plan = unbound_plan(&fixture, Vec::new(), Vec::new());
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::MAX)
        .run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.stderr, "deadline out of range");
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert!(!result.is_trusted_success());
}

#[test]
fn a_non_utf8_snapshot_path_is_refused_before_spawn() {
    let _lock = lock();
    let root = test_root("non-utf8-snapshot");
    let marker = root.join("marker");
    let fixture = root.join("tool");
    write_executable(
        &fixture,
        "touch \"${0%/*}/marker\" || exit $?\nprintf 'unsat\\n'",
    );
    let input = root.join("input.smt2");
    fs::write(&input, "input bytes\n").expect("input should be written");
    let input_path = input.to_str().expect("input path is UTF-8").to_string();
    let bad = non_utf8_dir(&root);
    let result = {
        let _env = TmpEnv::set(&bad);
        let plan = unbound_plan(&fixture, vec![input_path.clone()], vec![input_path.clone()]);
        LocalProcessRunner::new().run(&plan)
    };
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert_eq!(result.stderr, "snapshot path is not valid UTF-8");
    assert!(!marker.exists(), "the fixture must never have been spawned");
    assert!(directory_is_empty(&bad));
    sh::cleanup();
}

#[test]
fn strict_transcript_rejection_still_cleans_the_owned_snapshot() {
    let _lock = lock();
    let root = test_root("strict-transcript-cleanup");
    let fixture = root.join("tool");
    write_executable(
        &fixture,
        r#"case "$1" in --version|-version) printf 'fixture\n'; exit 0;; esac
cat "$1" >/dev/null || exit $?
printf '%s\n' '[{"severity":"error","message":"failed"}]'
exit 0"#,
    );
    let input = root.join("input.lean");
    fs::write(&input, "input bytes\n").expect("input should be written");
    let input_path = input.to_str().expect("input path is UTF-8").to_string();
    let tmp = root.join("tmp");
    fs::create_dir_all(&tmp).expect("tmp directory should be created");
    let plan = InvocationPlan {
        kind: CommandKind::Lean,
        executable: fixture.to_str().expect("fixture path UTF-8").to_string(),
        args: vec![input_path.clone()],
        working_directory: None,
        input_files: vec![input_path],
        obligation_id: None,
        binding: None,
    };
    let result = {
        let _env = TmpEnv::set(&tmp);
        LocalProcessRunner::new().run(&plan)
    };
    assert_lean(
        &result,
        "[{\"severity\":\"error\",\"message\":\"failed\"}]\n",
        "",
        "strict transcript rejection control",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, Some(0));
    assert_eq!(
        result.stdout,
        "[{\"severity\":\"error\",\"message\":\"failed\"}]\n"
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
    assert!(
        directory_is_empty(&tmp),
        "snapshot leaked after strict transcript rejection"
    );
}
