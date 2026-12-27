# Plan — karpal-verify unit U21: runner mechanics (crate 10, R4 fixes for P2 #16, #17, #18, #19, #21)

Unit of `audit-0.10-karpal-verify-plan.md`. Fixes R4 findings 16, 17, 18, 19, 21 (report https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759245180, triage https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759356667) and the `CHANGELOG.md` lines they imply. Base: the tip that contains U15, U16 and U17 (wave B) — this unit touches `runner.rs` after U17 is done with it and `report.rs`/`session.rs` after U16.

## Oracle (binding)

1. The reviewer's probe, replayed against **your** HEAD from a scratch `git worktree add --detach /tmp/u21-scratch <your HEAD>`: `bash /tmp/verify-r4-astra-evidence/probe.sh` (prints `results.XXXXXX`). Use the latest adapted probe (`/tmp/verify-r4-astra-evidence/probe/u17-r4-adapted.rs`, else U16's, else U15's) as your starting copy; save yours as `/tmp/verify-r4-astra-evidence/probe/u21-r4-adapted.rs` and state every adaptation. Baseline at `98abe9b` (`results.Ul2aK3/`, re-confirmed `results.HKKNGm/`):
   - `simultaneous.log`: `fast Sat …` then `slow Failure … stderr="missing input '/tmp/…/karpal-verify-<pid>-<prefix>…'"` — overlapping checks of identical bytes share one snapshot and the fast guard removes it (R4 #16).
   - `pause.log`: `late Unsat trusted=true cert_false=true …` with `late elapsed=842.733046ms` on a 400 ms budget — completion observed after the deadline is accepted (R4 #17); `fifo … stderr="deadline exceeded after 20ms"` with `fifo elapsed=450.836427ms` — the initial read waits on a FIFO (R4 #17); `max duration panic=true` (R4 #18); `tmpdir Failure … stderr="missing input '/tmp/…/\\ufffd/karpal-verify-…'"` — a non-UTF-8 temp directory becomes a U+FFFD path (R4 #19); `actual snapshot residue [PosixPath('…/karpal-verify-<pid>-….lean')]` — the missing-argument path leaks its snapshot (R4 #16).
   - `probe.log` `ci custom`: with `lean_dir` set to a custom directory the CI manifest and report links still point at `<root>/lean/` (R4 #21; quote the lines you replay).

After this unit: `simultaneous.log` shows two distinct snapshot paths and both readers `Sat`; `pause.log` shows `late Failure … stderr="deadline exceeded after 400ms"` with elapsed ≥ 400 ms, `fifo Failure … stderr="input is not a regular file: <path>"` with elapsed under 100 ms, `max duration panic=false` (the run returns a `Failure` whose stderr is `deadline out of range`), `tmpdir Failure … stderr="snapshot path is not valid UTF-8"` with the fixture never spawned, and `actual snapshot residue []`; `ci custom` writes `<root>/<custom dir>/<module>.manifest.json` and the markdown links point into that directory.

## Operator directives (binding)

- **Every invocation owns its snapshot.** Two runs of the same bytes get two files; nobody reuses anybody's; the cleanup guard exists from the moment the file exists, on every exit path.
- **The deadline is checked after every wait and before every success.** A child that finished while the parent was not looking is a deadline failure once the deadline has passed; reading the input is bounded the same way, and only a regular file is ever read.
- **No lossy path reaches a child.** A snapshot path that is not UTF-8 is refused before spawn with a typed failure; the artifact helper's `expect` is replaced by a typed error.
- **Links come from the record.** The CI manifest and report links are derived from the Lean artifact record the report actually carries, never from a hard-coded directory.
- Breaking API changes are acceptable and get a `CHANGELOG.md` line. Never weaken an assertion, never disable a test, never add a fixture that skips silently.

## Starting point (read at your base; verify each line before relying on it)

- `karpal-verify/src/runner.rs:371–415` (`snapshot_file`): on `AlreadyExists` with equal bytes it returns the existing path; `:623–647` (U15 may have moved these lines): the guard is installed only after the argument rewrite succeeded, so the "input is not the last argument"/"ambiguous input"/"does not pass its input file" paths drop the file on the floor.
- `:479–492` (`StreamCapture::wait`): `if *done { return true }` precedes the expiry check; `:706–731` (`try_wait` loop): `Ok(Some(status)) => break status` with no expiry check; `:750–777`: the readers' `wait` likewise.
- `:563–565`: `let deadline_at = started + self.per_process;` (panics on overflow); `:1307` (`probe_backend_version`): `Instant::now() + remaining`.
- `:570–575`: `fs::read(input)` before any metadata check (blocks on a FIFO); `:623`: `snapshot.to_string_lossy()`.
- `karpal-verify/src/artifact.rs:631–635`: `path_to_string` uses `expect("artifact path must be UTF-8")`.
- `karpal-verify/src/session.rs:222–240`, `:294–302`: the manifest path is `root.join("lean").join(format!("{module}.manifest.json"))` regardless of where the Lean artifact was written (`ArtifactLayout::lean_dir`, validated by `ArtifactLayout::validate`).
- `karpal-verify/tests/deadlines.rs`, `tests/runner_policy.rs`, `tests/common/sh.rs`: the existing runner fixtures; adapt, never delete.

## Design (binding)

### 1. Unique owned snapshots (`runner.rs`)

`snapshot_file` never returns an existing path: `create_new`, and on `AlreadyExists` advance the nonce (no content comparison); the stem carries a per-process counter **and** a nanosecond timestamp so that stale files from a crashed earlier process never collide (`karpal-verify-{pid}-{nanos}-{prefix}`); after the write error the file is removed. In `run`, create the guard (`SnapshotGuard`) immediately after the snapshot exists and before the argument rewrite, so every later return drops it; remove every later explicit `drop(snapshot_guard)` that the ownership now makes redundant (keep the ones before `spawn` that must precede an error return — state which you kept).

### 2. Deadline after waits (`runner.rs`)

- `StreamCapture::wait(deadline_at)`: on entry and after every wake, `if Instant::now() >= deadline_at { return false }` **before** returning `*done`.
- `try_wait` loop: `Ok(Some(status))` → if `Instant::now() >= deadline_at`, kill/wait, drop the guard, and return the deadline failure (same builder as the expiry arm); only then `break status`.
- The readers' waits (`:750–777`) get the same ordering.
- `probe_backend_version` keeps its budget semantics; `Instant::now() + remaining` becomes `checked_add` with the same overflow failure as §3.

### 3. Overflow (`runner.rs`)

`started.checked_add(self.per_process)` — `None` → `ExecutionResult` with `status: Failure`, stderr exactly `deadline out of range`, `exit_code: None`, never a panic. Document the behaviour on `LocalProcessRunner::with_deadline`.

### 4. Input acquisition (`runner.rs`)

Before `fs::read(input)`: `fs::metadata(input)` — an error is today's `artifact missing: {input}`; `!metadata.is_file()` → `Failure` with stderr exactly `input is not a regular file: {input}` (symlinks to regular files are files; directories, FIFOs, sockets and devices are refused without opening them). Then read. The read itself is not time-bounded (a regular file on a hung filesystem is outside this unit's scope — say so in the doc comment).

### 5. Native paths (`runner.rs`, `artifact.rs`)

- `snapshot.to_str()` → `None` → `Failure` with stderr exactly `snapshot path is not valid UTF-8`, the guard dropped, nothing spawned.
- `artifact.rs::path_to_string` returns `Result<String, ArtifactError>`; `ArtifactLayout::validate` already refuses non-UTF-8 directories (`ArtifactError::NonUtf8Dir`), so the helper's error is `ArtifactError::Invalid(ObligationError::…)`? No — add `ArtifactError::NonUtf8Path { path: PathBuf }` (breaking enum addition; fix exhaustive matches) and use it wherever the helper is called on a record path.

### 6. CI links from the record (`session.rs`)

`write_report_files` derives the manifest path from `report.lean_module.artifact_path` (the validated record): its parent directory and `{module_name}.manifest.json`; when no artifact path is present, `root.join("lean")` as today. The markdown links (`render_report_markdown_with_links`) use that same path. `write_lean_manifest_with_report_links` is unchanged.

### 7. CHANGELOG

One contiguous block of `karpal-verify —` bullets immediately after the U17 block in `### Changed (0.10 audit)`: unique owned snapshots and the guard on every exit path; deadline checked after waits and before success; a non-regular input is refused without opening; `deadline out of range` on overflow; non-UTF-8 snapshot paths refused before spawn; `ArtifactError::NonUtf8Path` (breaking enum addition); CI manifest and links follow the Lean record's directory.

## File list

`karpal-verify/src/runner.rs`, `karpal-verify/src/artifact.rs` (`path_to_string` and its callers, the error enum), `karpal-verify/src/session.rs`, `karpal-verify/tests/runner_policy.rs`, `karpal-verify/tests/deadlines.rs`, `karpal-verify/tests/snapshots.rs` (new), `karpal-verify/tests/common/sh.rs` (fixtures only), `karpal-verify/tests/session_ci.rs` (or the existing session test file — name it), `CHANGELOG.md`, `/tmp/verify-r4-astra-evidence/probe/u21-r4-adapted.rs`. If a file outside this list breaks, do **not** edit it — report the failure verbatim and stop.

## Mutants (each must die by test; a compile failure is not a kill)

1. `snapshot_reused` — return the existing path on equal bytes again.
2. `guard_installed_late` — install the guard only after the rewrite.
3. `expiry_after_completion` — `wait` returns `*done` before the expiry check.
4. `try_wait_accepts_late` — drop the expiry check on `Ok(Some(status))`.
5. `fifo_read` — remove the regular-file check.
6. `deadline_unchecked_add` — back to `started + self.per_process`.
7. `lossy_path` — back to `to_string_lossy`.
8. `ci_links_hardcoded` — manifest path from `root.join("lean")` always.

## Tests (names are the contract; exact values)

In `karpal-verify/tests/snapshots.rs` (new; a `static TMP_LOCK: Mutex<()>` serialises the tests that set `TMPDIR`, which they set once inside the lock with `unsafe { std::env::set_var }` and restore after):
- `every_invocation_owns_a_unique_snapshot` — two plans with identical bytes run concurrently on two threads under an observing runner that records the argv it receives: the two snapshot paths differ, both exist while both run (assert from inside the fixture by touching a marker), and after both return neither exists.
- `a_snapshot_is_removed_on_every_exit_path` — for each refusal path (unbound plan with no argument naming the input; bound plan with the input not last; ambiguous extra argument; non-UTF-8 snapshot path): the temp directory is empty after the call.
- `completion_observed_after_the_deadline_is_a_failure` — a `sh` fixture that closes stdout and stderr, then `kill -STOP "$PPID"`, sleeps past the deadline, `kill -CONT "$PPID"`, exits 0; deadline 200 ms: `status == Failure`, stderr exactly `deadline exceeded after 200ms`, `exit_code == None`, `is_trusted_success() == false`.
- `a_fifo_input_is_refused_without_waiting` — `mkfifo` input: `Failure`, stderr exactly `input is not a regular file: {path}`, elapsed < 100 ms under a 20 ms deadline, `artifact_digest_at_execution == None`.
- `a_directory_input_is_refused_without_waiting` — same with a directory.
- `a_representable_deadline_does_not_panic` — `Duration::MAX`: `Failure`, stderr exactly `deadline out of range`.
- `a_non_utf8_snapshot_path_is_refused_before_spawn` — `TMPDIR` set to a path ending in byte `0xFF`: `Failure`, stderr exactly `snapshot path is not valid UTF-8`, the fixture never spawned (marker file absent).

In `karpal-verify/tests/session_ci.rs` (or the existing session test file):
- `ci_manifest_links_follow_the_validated_lean_directory` — layout with `lean_dir = <root>/lean-custom`: `write_report_files` writes `<root>/lean-custom/<module>.manifest.json`, nothing under `<root>/lean/`, and the markdown's manifest link points at the custom path.

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u21-<N>`, advanced on every retry)

```sh
bash -c 'set +e; G=target/gates/u21-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u21-<attempt>; mkdir -p "$G"; for i in 1 2 3; do RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --test snapshots --test deadlines --test runner_policy >> "$G/test-runner-x3.log" 2>&1 || { echo "run $i failed"; tail -40 "$G/test-runner-x3.log"; exit 1; }; done; grep -E "test result" "$G/test-runner-x3.log" | awk "{p+=\$4; f+=\$6} END {print \"runner suites x3 passed=\" p \" failed=\" f}"; echo "test-runner-x3.log exit=0"'
bash -c 'set +e; G=target/gates/u21-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -5; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u21-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u21-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u21-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u21-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; head -20 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u21-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'
```

Read every gate's own `exit=` line; a rolled-up `&&` chain is not evidence. Pin `RUSTUP_TOOLCHAIN` inline on every line.

## Report

Final SHA; `git ls-remote origin refs/heads/verify-u21` (both push URLs must report it); every gate's `exit=` line; the adapted probe's `simultaneous.log`, `pause.log` (`late`, `fifo`, `max duration`, `tmpdir`, `actual snapshot residue`) and `ci custom` lines from a fresh scratch worktree; the mutant table (name → verdict → killing test, from `--- FAILED` lines); the CHANGELOG block's line range; every ambiguity you resolved and how, including any out-of-list file that broke (verbatim) and whether you edited it (you must not without the orchestrator's approval in the session).
