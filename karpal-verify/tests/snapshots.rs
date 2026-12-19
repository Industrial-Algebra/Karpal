// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(all(feature = "std", unix))]

#[path = "common/sh.rs"]
mod sh;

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

fn test_root(name: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("karpal-verify-u21-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("test root should be created");
    root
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
    let markers_display = markers.display();
    let body = format!(
        r#"case "$1" in --version|-version) printf 'fixture\n'; exit 0;; esac
label="$1"
snapshot="$2"
printf '%s\n' "$@" > '{markers}/argv-'"$label"
touch '{markers}/started-'"$label"
i=0
while [ ! -e '{markers}/started-a' ] || [ ! -e '{markers}/started-b' ]; do
  i=$((i+1))
  if [ "$i" -gt 2000 ]; then exit 9; fi
  sleep 0.002
done
other=a
if [ "$label" = "a" ]; then other=b; fi
other_snapshot=$(sed -n '2p' '{markers}/argv-'"$other")
if [ -f "$snapshot" ] && [ -f "$other_snapshot" ]; then
  touch '{markers}/alive-'"$label"
fi
printf 'unsat\n'
"#,
        markers = markers_display
    );
    write_executable(&fixture, &body);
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
    assert_eq!(
        result_a.status,
        ExecutionStatus::Unsat,
        "stderr: {}",
        result_a.stderr
    );
    assert_eq!(
        result_b.status,
        ExecutionStatus::Unsat,
        "stderr: {}",
        result_b.stderr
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

    let _ = fs::remove_dir_all(&root);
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
        assert_eq!(result.stderr, "snapshot path is not valid UTF-8");
        assert!(
            directory_is_empty(&bad),
            "snapshot leaked after non-UTF-8 refusal"
        );
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn completion_observed_after_the_deadline_is_a_failure() {
    let _lock = lock();
    let root = test_root("late-completion");
    let fixture = root.join("tool");
    write_executable(
        &fixture,
        r#"case "$1" in --version|-version) printf 'fixture\n'; exit 0;; esac
target="$PPID"
main="$$"
exec 1>&- 2>&-
(
  while [ -r "/proc/$main/stat" ]; do
    read -r _ _ state _ < "/proc/$main/stat" 2>/dev/null || break
    [ "$state" = "Z" ] && break
  done
  kill -CONT "$target"
) &
kill -STOP "$target"
sleep 0.4
exit 0"#,
    );
    let plan = unbound_plan(&fixture, Vec::new(), Vec::new());
    let started = Instant::now();
    let result = LocalProcessRunner::new()
        .with_deadline(Duration::from_millis(200))
        .run(&plan);
    let elapsed = started.elapsed();
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.stderr, "deadline exceeded after 200ms");
    assert_eq!(result.exit_code, None);
    assert!(!result.is_trusted_success());
    assert!(
        elapsed >= Duration::from_millis(200),
        "the child must complete after the deadline: {elapsed:?}"
    );
    let _ = fs::remove_dir_all(&root);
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
    assert_eq!(
        result.stderr,
        format!("input is not a regular file: {fifo_string}")
    );
    assert_eq!(result.artifact_digest_at_execution, None);
    assert!(
        elapsed < Duration::from_millis(100),
        "the FIFO must be refused without opening: {elapsed:?}"
    );
    let _ = fs::remove_dir_all(&root);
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
    assert_eq!(
        result.stderr,
        format!("input is not a regular file: {directory_string}")
    );
    assert_eq!(result.artifact_digest_at_execution, None);
    assert!(
        elapsed < Duration::from_millis(100),
        "the directory must be refused without opening: {elapsed:?}"
    );
    let _ = fs::remove_dir_all(&root);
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
    assert!(!result.is_trusted_success());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_non_utf8_snapshot_path_is_refused_before_spawn() {
    let _lock = lock();
    let root = test_root("non-utf8-snapshot");
    let marker = root.join("marker");
    let fixture = root.join("tool");
    write_executable(
        &fixture,
        &format!("touch '{}'\nprintf 'unsat\\n'", marker.display()),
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
    assert_eq!(result.stderr, "snapshot path is not valid UTF-8");
    assert!(!marker.exists(), "the fixture must never have been spawned");
    assert!(directory_is_empty(&bad));
    sh::cleanup();
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn strict_transcript_rejection_still_cleans_the_owned_snapshot() {
    let _lock = lock();
    let root = test_root("strict-transcript-cleanup");
    let fixture = root.join("tool");
    write_executable(
        &fixture,
        r#"case "$1" in --version|-version) printf 'fixture\n'; exit 0;; esac
cat "$1" >/dev/null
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
    assert_eq!(result.status, ExecutionStatus::Failure);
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
    let _ = fs::remove_dir_all(&root);
}
