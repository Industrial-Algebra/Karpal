#!/usr/bin/env python3
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from mutation_support import HISTORICAL_REV, run_suite

FOCUSED_TEST = '''
#[cfg(test)]
#[test]
fn finished_pipe_after_exit_check() {
 let cap = StreamCapture::spawn(std::io::Cursor::new(b"unsat".to_vec()));
 let start=Instant::now();let deadline=start+Duration::from_millis(50);
 assert!(cap.wait(deadline)); // pipe done while child completion is already visible within the budget
 assert!(Instant::now()<deadline);
 std::thread::sleep(Duration::from_millis(60)); // scheduling gap after the child completion test
 assert!(!cap.wait(deadline));
}
'''
T = lambda *n: ['-p', 'karpal-verify', '--test', *n]
MUTANTS = [
 ("snapshot_reused", [
   ("replace", "karpal-verify/src/runner.rs", '            format!("karpal-verify-{pid}-{nanos}-{counter}-{prefix}")', '            format!("karpal-verify-{pid}-{prefix}")'),
   ("replace", "karpal-verify/src/runner.rs", '            format!("karpal-verify-{pid}-{nanos}-{counter}-{prefix}-{nonce}")', '            format!("karpal-verify-{pid}-{prefix}-{nonce}")'),
   ("replace", "karpal-verify/src/runner.rs",
    '            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {\n                nonce += 1;\n',
    '            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {\n'
    '                if let Ok(existing) = fs::read(&path)\n'
    '                    && existing == bytes\n'
    '                {\n'
    '                    return Ok(path);\n'
    '                }\n'
    '                nonce += 1;\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots'], ['-p', 'karpal-verify', '--lib', 'snapshot_file_never_reuses']]),
 ("guard_installed_late", [
   ("replace", "karpal-verify/src/runner.rs", '        let mut snapshot_guard = None;\n', '        let mut snapshot_guard: Option<SnapshotGuard> = None;\n        let mut late_guard_path: Option<PathBuf> = None;\n'),
   ("replace", "karpal-verify/src/runner.rs", '            snapshot_guard = Some(SnapshotGuard { path: snapshot });\n', '            late_guard_path = Some(snapshot.clone());\n'),
   ("replace", "karpal-verify/src/runner.rs", '        let mut command = Command::new(&plan.executable);', '        snapshot_guard = late_guard_path.map(|path| SnapshotGuard { path });\n        let mut command = Command::new(&plan.executable);')],
  [['-p', 'karpal-verify', '--test', 'snapshots']]),
 ("expiry_after_completion", [
   ("replace", "karpal-verify/src/runner.rs",
    '            if Instant::now() >= deadline_at {\n                return false;\n            }\n            if *done {\n                return true;\n            }\n',
    '            if *done {\n                return true;\n            }\n            if Instant::now() >= deadline_at {\n                return false;\n            }\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots'], ['-p', 'karpal-verify', '--test', 'deadlines'], ['-p', 'karpal-verify', '--lib', 'finished_pipe_after_exit_check']]),
 ("try_wait_accepts_late", [
   ("replace", "karpal-verify/src/runner.rs",
    '                Ok(Some(status)) => {\n'
    '                    if Instant::now() >= deadline_at {\n'
    '                        let _ = child.kill();\n'
    '                        let _ = child.wait();\n'
    '                        let stdout = stdout_capture.bytes();\n'
    '                        let stderr = stderr_capture.bytes();\n'
    '                        let truncated = stdout_capture.truncated() || stderr_capture.truncated();\n'
    '                        return deadline_failure(\n'
    '                            plan,\n'
    '                            self.per_process,\n'
    '                            stdout,\n'
    '                            stderr,\n'
    '                            truncated,\n'
    '                            backend_version,\n'
    '                            artifact_digest_at_execution,\n'
    '                        );\n'
    '                    }\n'
    '                    break status;\n'
    '                }\n',
    '                Ok(Some(status)) => break status,\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots'], ['-p', 'karpal-verify', '--test', 'deadlines']]),
 ("late_completion_unchecked", [
   ("replace", "karpal-verify/src/runner.rs",
    '            if Instant::now() >= deadline_at {\n                return false;\n            }\n            if *done {\n                return true;\n            }\n',
    '            if *done {\n                return true;\n            }\n            if Instant::now() >= deadline_at {\n                return false;\n            }\n'),
   ("replace", "karpal-verify/src/runner.rs",
    '                Ok(Some(status)) => {\n'
    '                    if Instant::now() >= deadline_at {\n'
    '                        let _ = child.kill();\n'
    '                        let _ = child.wait();\n'
    '                        let stdout = stdout_capture.bytes();\n'
    '                        let stderr = stderr_capture.bytes();\n'
    '                        let truncated = stdout_capture.truncated() || stderr_capture.truncated();\n'
    '                        return deadline_failure(\n'
    '                            plan,\n'
    '                            self.per_process,\n'
    '                            stdout,\n'
    '                            stderr,\n'
    '                            truncated,\n'
    '                            backend_version,\n'
    '                            artifact_digest_at_execution,\n'
    '                        );\n'
    '                    }\n'
    '                    break status;\n'
    '                }\n',
    '                Ok(Some(status)) => break status,\n')],
  [['-p', 'karpal-verify', '--test', 'snapshots'], ['-p', 'karpal-verify', '--test', 'deadlines']]),
 ("fifo_read", [("replace", "karpal-verify/src/runner.rs", '            if !metadata.is_file() {\n                return fail(format!("input is not a regular file: {input}"), None);\n            }\n', '')], [['-p', 'karpal-verify', '--test', 'snapshots']]),
 ("deadline_unchecked_add", [("replace", "karpal-verify/src/runner.rs", '        let Some(deadline_at) = started.checked_add(self.per_process) else {\n            return fail("deadline out of range".into(), None);\n        };', '        let deadline_at = started + self.per_process;')], [['-p', 'karpal-verify', '--test', 'snapshots']]),
 ("lossy_path", [("replace", "karpal-verify/src/runner.rs",
    '            let snapshot_valid = snapshot_guard\n'
    '                .as_ref()\n'
    '                .and_then(|guard| guard.path.to_str())\n'
    '                .map(str::to_string);\n'
    '            let Some(snapshot_string) = snapshot_valid else {\n'
    '                drop(snapshot_guard);\n'
    '                return fail(\n'
    '                    "snapshot path is not valid UTF-8".into(),\n'
    '                    artifact_digest_at_execution,\n'
    '                );\n'
    '            };\n',
    '            let snapshot_string = snapshot_guard\n'
    '                .as_ref()\n'
    '                .map(|guard| guard.path.to_string_lossy().into_owned())\n'
    '                .unwrap_or_default();\n')], [['-p', 'karpal-verify', '--test', 'snapshots']]),
 ("ci_links_hardcoded", [("replace", "karpal-verify/src/session.rs",
    '            let directory = module\n'
    '                .artifact_path\n'
    '                .as_deref()\n'
    '                .and_then(|path| Path::new(path).parent())\n'
    '                .map(Path::to_path_buf)\n'
    '                .unwrap_or_else(|| root.join("lean"));',
    '            let _ = &module.artifact_path;\n            let directory = root.join("lean");')], [['-p', 'karpal-verify', '--test', 'session_ci']]),
]
MUTANTS = [{"name": n, "edits": e, "groups": g} for n, e, g in MUTANTS]
EXPECTED = {
 "snapshot_reused": {"verdict":"KILL", "failed_tests":["every_invocation_owns_a_unique_snapshot"]},
 "guard_installed_late": {"verdict":"KILL", "failed_tests":["a_non_utf8_snapshot_path_is_refused_before_spawn", "a_snapshot_is_removed_on_every_exit_path", "every_invocation_owns_a_unique_snapshot"]},
 "expiry_after_completion": {"verdict":"KILL", "failed_tests":["runner::finished_pipe_after_exit_check"]},
 "try_wait_accepts_late": {"verdict":"SURVIVOR"},
 "late_completion_unchecked": {"verdict":"KILL", "failed_tests":["completion_observed_after_the_deadline_is_a_failure"]},
 "fifo_read": {"verdict":"KILL", "failed_tests":["a_directory_input_is_refused_without_waiting", "a_fifo_input_is_refused_without_waiting"]},
 "deadline_unchecked_add": {"verdict":"KILL", "failed_tests":["a_representable_deadline_does_not_panic"]},
 "lossy_path": {"verdict":"KILL", "failed_tests":["a_non_utf8_snapshot_path_is_refused_before_spawn", "a_snapshot_is_removed_on_every_exit_path"]},
 "ci_links_hardcoded": {"verdict":"KILL", "failed_tests":["ci_manifest_links_follow_the_validated_lean_directory"]},
}
if __name__ == "__main__":
    only = set(sys.argv[1:]) or None
    run_suite("u31-u21", HISTORICAL_REV, MUTANTS, EXPECTED,
              injected_edit=("append", "karpal-verify/src/runner.rs", FOCUSED_TEST), only=only)
