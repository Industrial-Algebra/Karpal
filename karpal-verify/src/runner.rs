// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::{
    Certificate, CommandKind, InvocationPlan, LeanCertificate, LeanTheorem, Obligation,
    SmtCertificate, TrustError, VerificationBackend,
    json::{decode_quoted_string, decode_top_level_string_field},
};

#[cfg(feature = "std")]
use crate::hash::sha256_hex;
#[cfg(feature = "std")]
use core::time::Duration;
#[cfg(feature = "std")]
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{string::String, vec::Vec};

/// Maximum bytes retained for each output stream by the local runner.
pub const OUTPUT_CAP: usize = 4 * 1024 * 1024;

/// The reason values an SMT `(:reason-unknown …)` response may carry.
pub const SMT_REASON_UNKNOWN_VALUES: [&str; 4] = ["incomplete", "memout", "timeout", "unknown"];

/// Outcome of an external verification run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionStatus {
    Success,
    Failure,
    Sat,
    Unsat,
    Unknown,
    DryRun,
}

/// Parsed SMT output details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtOutput {
    pub status: Option<ExecutionStatus>,
    pub statuses: Vec<ExecutionStatus>,
    pub error_lines: Vec<String>,
    pub model: Option<String>,
    pub reason_unknown: Option<String>,
    pub non_response_lines: Vec<String>,
}

/// Verdict derived from an SMT solver transcript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmtVerdict {
    Sat,
    Unsat,
    Unknown,
    Untrusted(String),
}

impl SmtOutput {
    pub fn verdict(&self) -> SmtVerdict {
        if self.statuses.len() != 1 {
            return SmtVerdict::Untrusted(format!(
                "{} status tokens, expected exactly one",
                self.statuses.len()
            ));
        }
        if self.status != Some(self.statuses[0]) {
            return SmtVerdict::Untrusted(format!(
                "stored status {:?} disagrees with status token {:?}",
                self.status, self.statuses[0]
            ));
        }
        if let Some(first) = self.error_lines.first() {
            return SmtVerdict::Untrusted(format!("solver reported an error: {first}"));
        }
        if let Some(first) = self.non_response_lines.first() {
            return SmtVerdict::Untrusted(format!("non-response text: {first}"));
        }
        match self.statuses[0] {
            ExecutionStatus::Sat => SmtVerdict::Sat,
            ExecutionStatus::Unsat => SmtVerdict::Unsat,
            ExecutionStatus::Unknown => SmtVerdict::Unknown,
            other => SmtVerdict::Untrusted(format!("unexpected SMT status: {other:?}")),
        }
    }
}

/// One parsed Lean diagnostic line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanDiagnostic {
    pub file: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub severity: String,
    pub message: String,
    pub theorem_hits: Vec<String>,
}

/// Parsed Lean output details.
///
/// A line whose first non-whitespace character is `{` must be one complete
/// top-level JSON diagnostic record; any other such line is recorded in
/// `malformed_lines` and counts as an error (so the run is untrusted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanOutput {
    pub diagnostics: Vec<LeanDiagnostic>,
    pub theorem_hits: Vec<String>,
    pub sorry_count: usize,
    pub malformed_lines: Vec<String>,
}

/// Backend-specific verification policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerificationPolicy {
    pub kind: CommandKind,
    pub success_status: ExecutionStatus,
    pub witness_suffix: &'static str,
}

impl VerificationPolicy {
    pub fn for_kind(kind: CommandKind) -> Self {
        match kind {
            CommandKind::Smt => Self {
                kind,
                success_status: ExecutionStatus::Unsat,
                witness_suffix: "unsat",
            },
            CommandKind::Lean | CommandKind::Kani => Self {
                kind,
                success_status: ExecutionStatus::Success,
                witness_suffix: "ok",
            },
        }
    }

    pub fn accepts(self, status: ExecutionStatus) -> bool {
        status == self.success_status
    }
}

/// Result captured from a verifier invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub plan: InvocationPlan,
    pub status: ExecutionStatus,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub backend_version: Option<String>,
    pub smt_output: Option<SmtOutput>,
    pub lean_output: Option<LeanOutput>,
    pub artifact_digest_at_execution: Option<String>,
    pub output_truncated: bool,
}

impl ExecutionResult {
    pub fn verification_policy(&self) -> VerificationPolicy {
        VerificationPolicy::for_kind(self.plan.kind)
    }

    pub fn is_success(&self) -> bool {
        self.verification_policy().accepts(self.status)
    }

    pub fn is_trusted_success(&self) -> bool {
        if self.output_truncated {
            return false;
        }
        if self.exit_code != Some(0) {
            return false;
        }
        if classify_status(self.plan.kind, true, &self.stdout, &self.stderr) != self.status {
            return false;
        }
        match self.plan.kind {
            CommandKind::Smt => {
                if let Some(cache) = &self.smt_output
                    && *cache != parse_smt_output(&self.stdout, &self.stderr)
                {
                    return false;
                }
            }
            CommandKind::Lean => {
                if let Some(cache) = &self.lean_output
                    && *cache != parse_lean_output(&self.stdout, &self.stderr)
                {
                    return false;
                }
            }
            CommandKind::Kani => {}
        }
        let policy = self.verification_policy();
        if !policy.accepts(self.status) {
            return false;
        }
        match self.plan.kind {
            CommandKind::Smt => {
                let output = parse_smt_output(&self.stdout, &self.stderr);
                if !output.error_lines.is_empty() || output.statuses.len() != 1 {
                    return false;
                }
                !matches!(output.verdict(), SmtVerdict::Untrusted(_))
            }
            CommandKind::Lean => {
                let output = parse_lean_output(&self.stdout, &self.stderr);
                output.error_count() == 0 && output.sorry_count == 0
            }
            CommandKind::Kani => {
                let (success, failed) = kani_completion_records(&self.stdout, &self.stderr);
                success && !failed
            }
        }
    }

    /// Recompute the SMT parse from this result's transcript (`None` for other
    /// kinds); report diagnostics never read a stored cache.
    pub fn parsed_smt_output(&self) -> Option<SmtOutput> {
        (self.plan.kind == CommandKind::Smt).then(|| parse_smt_output(&self.stdout, &self.stderr))
    }

    /// Recompute the Lean parse from this result's transcript (`None` for other
    /// kinds); report diagnostics never read a stored cache.
    pub fn parsed_lean_output(&self) -> Option<LeanOutput> {
        (self.plan.kind == CommandKind::Lean).then(|| parse_lean_output(&self.stdout, &self.stderr))
    }

    pub fn belongs_to(&self, plan: &InvocationPlan) -> bool {
        self.plan == *plan
    }

    pub fn certificate_for(
        &self,
        position: usize,
        obligation: &Obligation,
    ) -> Result<Option<Certificate>, TrustError> {
        let Some(binding) = &self.plan.binding else {
            return Err(TrustError::Unbound);
        };
        if binding.backend() != self.plan.kind {
            return Err(TrustError::Mismatch {
                expected: format!("{:?}", binding.backend()),
                found: Some(format!("{:?}", self.plan.kind)),
            });
        }
        let expected = obligation.digest().map_err(TrustError::Invalid)?;
        let theorem_index = if binding.position() == Some(position)
            && binding.statement_digests().len() == 1
            && binding.statement_digests()[0] == expected
        {
            None
        } else if binding.position().is_none()
            && binding.statement_digests().get(position) == Some(&expected)
        {
            Some(position)
        } else {
            return Err(TrustError::Mismatch {
                expected,
                found: Some(format!(
                    "position {:?}, statement digests {:?}",
                    binding.position(),
                    binding.statement_digests()
                )),
            });
        };
        // A certificate is evidence about bytes that were hashed and executed;
        // a binding with no input digest has no bytes to certify.
        let Some(expected_artifact) = binding.input_digests().first() else {
            return Err(TrustError::ArtifactMismatch {
                expected: "a bound artifact digest".into(),
                found: None,
            });
        };
        if self.artifact_digest_at_execution.as_deref() != Some(expected_artifact.as_str()) {
            return Err(TrustError::ArtifactMismatch {
                expected: expected_artifact.clone(),
                found: self.artifact_digest_at_execution.clone(),
            });
        }
        if !self.is_trusted_success() {
            return Ok(None);
        }

        let backend = match self.plan.kind {
            CommandKind::Smt => SmtCertificate::NAME,
            CommandKind::Lean => LeanCertificate::NAME,
            CommandKind::Kani => crate::KaniCertificate::NAME,
        };

        let weight = self.verification_policy().witness_suffix;
        let witness = match theorem_index {
            Some(index) => format!("{}:{}:{}", self.plan.executable, weight, index),
            None => format!("{}:{}", self.plan.executable, weight),
        };

        let artifact_path = self.plan.input_files.first().cloned();
        let mut cert = Certificate::new(backend, obligation.summary(), witness)
            .with_obligation_digest(expected);
        if let Some(version) = &self.backend_version {
            cert = cert.with_backend_version(version.clone());
        }
        if let Some(path) = artifact_path {
            cert = cert.with_artifact_path(path);
        }
        Ok(Some(cert))
    }

    pub(crate) fn foreign_plan_result(plan: &InvocationPlan) -> Self {
        Self {
            plan: plan.clone(),
            status: ExecutionStatus::Failure,
            stdout: String::new(),
            stderr: "runner returned a result for a different plan".into(),
            exit_code: None,
            backend_version: None,
            smt_output: None,
            lean_output: None,
            artifact_digest_at_execution: None,
            output_truncated: false,
        }
    }
}

/// Runner abstraction for dry-run and local-process verification.
pub trait VerifierRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult;

    fn run_all(&self, plans: &[InvocationPlan]) -> Vec<ExecutionResult> {
        plans
            .iter()
            .map(|plan| {
                let result = self.run(plan);
                if result.belongs_to(plan) {
                    result
                } else {
                    ExecutionResult::foreign_plan_result(plan)
                }
            })
            .collect()
    }
}

/// Dry-run runner that never spawns processes.
pub struct DryRunner;

impl VerifierRunner for DryRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        ExecutionResult {
            plan: plan.clone(),
            status: ExecutionStatus::DryRun,
            stdout: plan.render_shell(),
            stderr: String::new(),
            exit_code: None,
            backend_version: None,
            smt_output: None,
            lean_output: None,
            artifact_digest_at_execution: None,
            output_truncated: false,
        }
    }
}

/// Local process runner using `std::process::Command`.
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub struct LocalProcessRunner {
    per_process: Duration,
}

#[cfg(feature = "std")]
impl LocalProcessRunner {
    pub fn new() -> Self {
        Self {
            per_process: Duration::from_secs(600),
        }
    }

    /// Set the per-process execution deadline. A deadline that cannot be added
    /// to the current instant (for example [`Duration::MAX`]) is reported as a
    /// `Failure` with stderr `deadline out of range` rather than panicking.
    pub fn with_deadline(mut self, per_process: core::time::Duration) -> Self {
        self.per_process = per_process;
        self
    }
}

#[cfg(feature = "std")]
impl Default for LocalProcessRunner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "std")]
struct SnapshotGuard {
    path: PathBuf,
}

#[cfg(feature = "std")]
impl Drop for SnapshotGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(feature = "std")]
fn snapshot_file(bytes: &[u8], digest: &str, input: &str) -> Result<PathBuf, String> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let extension = Path::new(input)
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| !extension.is_empty());
    let prefix = &digest[..digest.len().min(16)];
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let directory = std::env::temp_dir();
    let mut nonce = 0u32;
    loop {
        let stem = if nonce == 0 {
            format!("karpal-verify-{pid}-{nanos}-{counter}-{prefix}")
        } else {
            format!("karpal-verify-{pid}-{nanos}-{counter}-{prefix}-{nonce}")
        };
        let file_name = match extension {
            Some(extension) => format!("{stem}.{extension}"),
            None => stem,
        };
        let path = directory.join(file_name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes) {
                    let _ = fs::remove_file(&path);
                    return Err(format!("snapshot write failed: {error}"));
                }
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                nonce += 1;
                if nonce > 64 {
                    return Err(format!("snapshot path collision for {}", path.display()));
                }
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}

#[cfg(feature = "std")]
fn argument_names_input(arg: &str, input: &str, working_directory: Option<&str>) -> bool {
    if arg == input {
        return true;
    }
    if let Some(directory) = working_directory
        && Path::new(directory).join(arg) == Path::new(input)
    {
        return true;
    }
    false
}

#[cfg(feature = "std")]
struct StreamCapture {
    bytes: Arc<Mutex<Vec<u8>>>,
    discarded: Arc<AtomicUsize>,
    finished: Arc<(Mutex<bool>, Condvar)>,
}

#[cfg(feature = "std")]
impl StreamCapture {
    fn spawn(mut reader: impl Read + Send + 'static) -> Self {
        let capture = Self {
            bytes: Arc::new(Mutex::new(Vec::new())),
            discarded: Arc::new(AtomicUsize::new(0)),
            finished: Arc::new((Mutex::new(false), Condvar::new())),
        };
        let bytes = Arc::clone(&capture.bytes);
        let discarded = Arc::clone(&capture.discarded);
        let finished = Arc::clone(&capture.finished);
        std::thread::spawn(move || {
            let mut chunk = [0u8; 64 * 1024];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(read) => {
                        let mut stored = bytes.lock().unwrap_or_else(|e| e.into_inner());
                        let room = OUTPUT_CAP.saturating_sub(stored.len());
                        if read <= room {
                            stored.extend_from_slice(&chunk[..read]);
                        } else {
                            if room > 0 {
                                stored.extend_from_slice(&chunk[..room]);
                            }
                            discarded.fetch_add(read - room, Ordering::Relaxed);
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            let (lock, cvar) = &*finished;
            let mut done = lock.lock().unwrap_or_else(|e| e.into_inner());
            *done = true;
            cvar.notify_all();
        });
        capture
    }

    fn wait(&self, deadline_at: Instant) -> bool {
        let (lock, cvar) = &*self.finished;
        let mut done = lock.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if Instant::now() >= deadline_at {
                return false;
            }
            if *done {
                return true;
            }
            let remaining = deadline_at.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return false;
            }
            let (guard, _) = cvar
                .wait_timeout(done, remaining)
                .unwrap_or_else(|e| e.into_inner());
            done = guard;
        }
    }

    fn bytes(&self) -> Vec<u8> {
        self.bytes.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn truncated(&self) -> bool {
        self.discarded.load(Ordering::Relaxed) > 0
    }
}

#[cfg(feature = "std")]
fn format_deadline(duration: Duration) -> String {
    let seconds = duration.as_secs();
    let nanos = duration.subsec_nanos();
    if nanos == 0 {
        format!("{seconds}s")
    } else if seconds == 0 && nanos % 1_000_000 == 0 {
        format!("{}ms", duration.as_millis())
    } else {
        format!("{duration:?}")
    }
}

#[cfg(feature = "std")]
fn deadline_text(per_process: Duration) -> String {
    format!("deadline exceeded after {}", format_deadline(per_process))
}

#[cfg(feature = "std")]
fn deadline_failure(
    plan: &InvocationPlan,
    per_process: Duration,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    output_truncated: bool,
    backend_version: Option<String>,
    artifact_digest_at_execution: Option<String>,
) -> ExecutionResult {
    let stdout = String::from_utf8_lossy(&stdout).into_owned();
    let mut stderr = String::from_utf8_lossy(&stderr).into_owned();
    if !stderr.is_empty() && !stderr.ends_with('\n') {
        stderr.push('\n');
    }
    stderr.push_str(&deadline_text(per_process));
    ExecutionResult {
        plan: plan.clone(),
        status: ExecutionStatus::Failure,
        stdout,
        stderr,
        exit_code: None,
        backend_version,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution,
        output_truncated,
    }
}

/// Local process runner. A deadline bounds the whole execution: the version
/// probe, the spawn, the wait and output collection all draw on one budget.
/// Output is drained concurrently into bounded buffers; a stream past the cap
/// is reported via `output_truncated` rather than cut silently. If the deadline
/// expires while a grandchild still holds a pipe write end, the reader threads
/// are detached and finish when the last write end closes; the result does not
/// wait for them.
///
/// A bound plan passes exactly one file — its checked input; anything else
/// that resolves to a file is not an invocation this runner will bind.
///
/// Input acquisition checks that the checked path is a regular file before
/// reading it; the read itself is not time-bounded (a regular file on a hung
/// filesystem is outside the runner's deadline).
#[cfg(feature = "std")]
impl VerifierRunner for LocalProcessRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        let started = Instant::now();
        let mut artifact_digest_at_execution = None;
        let mut execution_args = plan.args.clone();
        let mut snapshot_guard = None;
        let fail = |stderr: String, digest: Option<String>| ExecutionResult {
            plan: plan.clone(),
            status: ExecutionStatus::Failure,
            stdout: String::new(),
            stderr,
            exit_code: None,
            backend_version: None,
            smt_output: None,
            lean_output: None,
            artifact_digest_at_execution: digest,
            output_truncated: false,
        };
        let Some(deadline_at) = started.checked_add(self.per_process) else {
            return fail("deadline out of range".into(), None);
        };

        if let Some(binding) = &plan.binding {
            if plan.input_files.len() != binding.input_digests().len() {
                return fail(
                    format!(
                        "input set differs from the binding: {} files, {} digests",
                        plan.input_files.len(),
                        binding.input_digests().len()
                    ),
                    None,
                );
            }
            if plan.input_files.is_empty() {
                return fail("the input is not the last argument".into(), None);
            }
            let input = &plan.input_files[0];
            let working_directory = plan.working_directory.as_deref();
            if plan
                .args
                .last()
                .is_none_or(|arg| !argument_names_input(arg, input, working_directory))
            {
                return fail("the input is not the last argument".into(), None);
            }
            let last_index = plan.args.len() - 1;
            for (index, arg) in plan.args.iter().enumerate() {
                if index == last_index {
                    continue;
                }
                if argument_names_input(arg, input, working_directory) {
                    return fail(
                        format!("ambiguous input: argument {index} also names the checked input"),
                        None,
                    );
                }
            }
            for (index, arg) in plan.args.iter().enumerate() {
                if index == last_index {
                    continue;
                }
                let path = if Path::new(arg).is_absolute() {
                    PathBuf::from(arg)
                } else if let Some(directory) = working_directory {
                    Path::new(directory).join(arg)
                } else {
                    PathBuf::from(arg)
                };
                if fs::metadata(&path).ok().map(|m| m.is_file()) != Some(true) {
                    continue;
                }
                return fail(
                    format!("unexpected file argument {index}: {}", path.display()),
                    None,
                );
            }
            for (path, expected) in plan
                .input_files
                .iter()
                .skip(1)
                .zip(binding.input_digests().iter().skip(1))
            {
                let bytes = match fs::metadata(path) {
                    Ok(metadata) if metadata.is_file() => match fs::read(path) {
                        Ok(bytes) => bytes,
                        Err(_) => {
                            return fail(
                                format!("project input changed after export: {path}"),
                                None,
                            );
                        }
                    },
                    _ => {
                        return fail(format!("project input changed after export: {path}"), None);
                    }
                };
                if sha256_hex(&bytes) != *expected {
                    return fail(format!("project input changed after export: {path}"), None);
                }
            }
        }

        if let Some(input) = plan.input_files.first() {
            let metadata = match fs::metadata(input) {
                Ok(metadata) => metadata,
                Err(_) => {
                    return fail(format!("artifact missing: {input}"), None);
                }
            };
            if !metadata.is_file() {
                return fail(format!("input is not a regular file: {input}"), None);
            }
            let bytes = match fs::read(input) {
                Ok(bytes) => bytes,
                Err(_) => {
                    return fail(format!("artifact missing: {input}"), None);
                }
            };
            let digest = sha256_hex(&bytes);
            artifact_digest_at_execution = Some(digest.clone());
            if let Some(binding) = &plan.binding {
                let expected = &binding.input_digests()[0];
                if digest.as_str() != expected.as_str() {
                    return fail(
                        format!("artifact changed after export: {expected} != {digest}"),
                        artifact_digest_at_execution,
                    );
                }
            }
            let snapshot = match snapshot_file(&bytes, &digest, input) {
                Ok(path) => path,
                Err(error) => {
                    return fail(error, artifact_digest_at_execution);
                }
            };
            snapshot_guard = Some(SnapshotGuard { path: snapshot });
            let snapshot_valid = snapshot_guard
                .as_ref()
                .and_then(|guard| guard.path.to_str())
                .map(str::to_string);
            let Some(snapshot_string) = snapshot_valid else {
                drop(snapshot_guard);
                return fail(
                    "snapshot path is not valid UTF-8".into(),
                    artifact_digest_at_execution,
                );
            };
            if plan.binding.is_some() {
                let last = execution_args.len() - 1;
                execution_args[last] = snapshot_string;
            } else {
                let mut replaced = false;
                for arg in &mut execution_args {
                    if argument_names_input(arg, input, plan.working_directory.as_deref()) {
                        *arg = snapshot_string.clone();
                        replaced = true;
                    }
                }
                if !replaced {
                    return fail(
                        "plan does not pass its input file".into(),
                        artifact_digest_at_execution,
                    );
                }
            }
        }

        let mut command = Command::new(&plan.executable);
        command.args(&execution_args);
        if let Some(dir) = &plan.working_directory {
            command.current_dir(dir);
        }
        command.stdout(Stdio::piped()).stderr(Stdio::piped());

        let remaining = deadline_at.saturating_duration_since(Instant::now());
        let backend_version = probe_backend_version(
            &plan.executable,
            plan.working_directory.as_deref(),
            remaining,
        );
        if Instant::now() >= deadline_at {
            drop(snapshot_guard);
            return deadline_failure(
                plan,
                self.per_process,
                Vec::new(),
                Vec::new(),
                false,
                backend_version,
                artifact_digest_at_execution,
            );
        }

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(err) => {
                drop(snapshot_guard);
                return ExecutionResult {
                    plan: plan.clone(),
                    status: ExecutionStatus::Failure,
                    stdout: String::new(),
                    stderr: err.to_string(),
                    exit_code: None,
                    backend_version,
                    smt_output: None,
                    lean_output: None,
                    artifact_digest_at_execution,
                    output_truncated: false,
                };
            }
        };

        let stdout_capture = StreamCapture::spawn(
            child
                .stdout
                .take()
                .expect("piped stdout handle should be present"),
        );
        let stderr_capture = StreamCapture::spawn(
            child
                .stderr
                .take()
                .expect("piped stderr handle should be present"),
        );

        let exit_status = loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if Instant::now() >= deadline_at {
                        let _ = child.kill();
                        let _ = child.wait();
                        let stdout = stdout_capture.bytes();
                        let stderr = stderr_capture.bytes();
                        let truncated = stdout_capture.truncated() || stderr_capture.truncated();
                        return deadline_failure(
                            plan,
                            self.per_process,
                            stdout,
                            stderr,
                            truncated,
                            backend_version,
                            artifact_digest_at_execution,
                        );
                    }
                    break status;
                }
                Ok(None) => {
                    let remaining = deadline_at.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        let _ = child.kill();
                        let _ = child.wait();
                        let stdout = stdout_capture.bytes();
                        let stderr = stderr_capture.bytes();
                        let truncated = stdout_capture.truncated() || stderr_capture.truncated();
                        return deadline_failure(
                            plan,
                            self.per_process,
                            stdout,
                            stderr,
                            truncated,
                            backend_version,
                            artifact_digest_at_execution,
                        );
                    }
                    std::thread::sleep(remaining.min(Duration::from_millis(100)));
                }
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return ExecutionResult {
                        plan: plan.clone(),
                        status: ExecutionStatus::Failure,
                        stdout: String::new(),
                        stderr: err.to_string(),
                        exit_code: None,
                        backend_version,
                        smt_output: None,
                        lean_output: None,
                        artifact_digest_at_execution,
                        output_truncated: false,
                    };
                }
            }
        };

        let stdout_done = stdout_capture.wait(deadline_at);
        let stderr_done = stderr_capture.wait(deadline_at);
        if !stdout_done || !stderr_done {
            let stdout = stdout_capture.bytes();
            let stderr = stderr_capture.bytes();
            let truncated = stdout_capture.truncated() || stderr_capture.truncated();
            return deadline_failure(
                plan,
                self.per_process,
                stdout,
                stderr,
                truncated,
                backend_version,
                artifact_digest_at_execution,
            );
        }

        let stdout_bytes = stdout_capture.bytes();
        let stderr_bytes = stderr_capture.bytes();
        let output_truncated = stdout_capture.truncated() || stderr_capture.truncated();
        let stdout = String::from_utf8_lossy(&stdout_bytes).into_owned();
        let mut stderr = String::from_utf8_lossy(&stderr_bytes).into_owned();
        let process_success = exit_status.success();
        let mut status = classify_status(plan.kind, process_success, &stdout, &stderr);
        if plan.kind == CommandKind::Kani && !kani_has_completion_record(&stdout, &stderr) {
            if !stderr.is_empty() && !stderr.ends_with('\n') {
                stderr.push('\n');
            }
            stderr.push_str("kani: no completion record");
            status = classify_status(plan.kind, process_success, &stdout, &stderr);
        }
        let smt_output = match plan.kind {
            CommandKind::Smt => Some(parse_smt_output(&stdout, &stderr)),
            CommandKind::Lean | CommandKind::Kani => None,
        };
        let lean_output = match plan.kind {
            CommandKind::Lean => Some(parse_lean_output(&stdout, &stderr)),
            CommandKind::Smt | CommandKind::Kani => None,
        };
        ExecutionResult {
            plan: plan.clone(),
            status,
            stdout,
            stderr,
            exit_code: exit_status.code(),
            backend_version,
            smt_output,
            lean_output,
            artifact_digest_at_execution,
            output_truncated,
        }
    }
}

fn classify_status(
    kind: CommandKind,
    process_success: bool,
    stdout: &str,
    stderr: &str,
) -> ExecutionStatus {
    match kind {
        CommandKind::Smt => {
            if !process_success {
                return ExecutionStatus::Failure;
            }
            match parse_smt_output(stdout, stderr).verdict() {
                SmtVerdict::Unsat => ExecutionStatus::Unsat,
                SmtVerdict::Sat => ExecutionStatus::Sat,
                SmtVerdict::Unknown => ExecutionStatus::Unknown,
                SmtVerdict::Untrusted(_) => ExecutionStatus::Failure,
            }
        }
        CommandKind::Lean => {
            let parsed = parse_lean_output(stdout, stderr);
            if process_success && parsed.error_count() == 0 && parsed.sorry_count == 0 {
                ExecutionStatus::Success
            } else {
                ExecutionStatus::Failure
            }
        }
        // The positive completion record is Kani's documented summary format;
        // U4 confirms it against a live run. Until then Kani certifies nothing
        // whose transcript lacks the record (fail-closed either way).
        CommandKind::Kani => {
            let (success, failed) = kani_completion_records(stdout, stderr);
            if process_success && success && !failed {
                ExecutionStatus::Success
            } else {
                ExecutionStatus::Failure
            }
        }
    }
}

fn kani_completion_records(stdout: &str, stderr: &str) -> (bool, bool) {
    let mut success = false;
    let mut failed = false;
    for line in stdout.lines().chain(stderr.lines()) {
        match line.trim() {
            "VERIFICATION:- SUCCESSFUL" => success = true,
            "VERIFICATION:- FAILED" => failed = true,
            _ => {}
        }
    }
    (success, failed)
}

fn kani_has_completion_record(stdout: &str, stderr: &str) -> bool {
    let (success, failed) = kani_completion_records(stdout, stderr);
    success || failed
}

/// Parse SMT solver output into structured details. Both streams are scanned:
/// error lines may appear in either, and any non-empty stderr contributes an
/// error line so a solver that complains cannot pass as a trusted run.
///
/// Stdout must be exactly one supported response: one status keyword (or a
/// whitespace-separated list of status keywords, recorded token by token),
/// optionally followed by one balanced `(:reason-unknown <value>)` block —
/// whose value must be exactly one allowed symbol or one JSON-style quoted
/// allowed symbol — or, only after a `sat` status, one balanced `(model …)`
/// block. Anything else is recorded in `non_response_lines` and makes the
/// transcript untrusted.
pub fn parse_smt_output(stdout: &str, stderr: &str) -> SmtOutput {
    let mut status = None;
    let mut statuses = Vec::new();
    let mut error_lines = Vec::new();
    let mut model_lines = Vec::new();
    let mut reason_unknown = None;
    let mut non_response_lines = Vec::new();
    let mut capture_model = false;
    let mut seen_block = false;

    let lines = stdout.lines().collect::<Vec<_>>();
    let mut index = 0;
    while index < lines.len() {
        let trimmed = lines[index].trim();
        if trimmed.is_empty() {
            index += 1;
            continue;
        }
        if let Some(token) = smt_status_token(trimmed) {
            record_smt_token(token, &mut status, &mut statuses, &mut error_lines);
            if token == "sat" {
                capture_model = true;
            }
            index += 1;
            continue;
        }
        let tokens = trimmed.split_whitespace().collect::<Vec<_>>();
        if tokens.len() > 1 && tokens.iter().all(|token| smt_status_token(token).is_some()) {
            for token in tokens {
                record_smt_token(token, &mut status, &mut statuses, &mut error_lines);
                if token == "sat" {
                    capture_model = true;
                }
            }
            index += 1;
            continue;
        }
        if is_smt_error_line(trimmed) {
            error_lines.push(trimmed.to_string());
            index += 1;
            continue;
        }
        let reason_start = starts_with_token(trimmed, "(:reason-unknown");
        let model_start = starts_with_token(trimmed, "(model");
        if reason_start || model_start {
            let (valid, block, next) = take_balanced_block(&lines, index);
            index = next;
            let allowed = valid
                && !seen_block
                && if model_start {
                    capture_model
                } else {
                    !statuses.is_empty()
                };
            if model_start {
                if allowed {
                    seen_block = true;
                    model_lines.extend(block);
                } else {
                    non_response_lines.extend(block);
                }
            } else {
                let joined = block.join("\n");
                let value = smt_reason_value(&joined);
                if allowed && let Some(value) = value {
                    seen_block = true;
                    reason_unknown = Some(value);
                } else {
                    non_response_lines.extend(block);
                    reason_unknown = None;
                }
            }
            continue;
        }
        non_response_lines.push(trimmed.to_string());
        index += 1;
    }

    for line in stderr.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(token) = smt_status_token(trimmed) {
            record_smt_token(token, &mut status, &mut statuses, &mut error_lines);
            continue;
        }
        if is_smt_error_line(trimmed) {
            error_lines.push(trimmed.to_string());
        }
    }

    if !stderr.is_empty() {
        let first_line = stderr.lines().next().unwrap_or_default();
        error_lines.push(format!("solver wrote to stderr: {first_line}"));
    }

    SmtOutput {
        status,
        statuses,
        error_lines,
        model: (!model_lines.is_empty()).then(|| model_lines.join("\n")),
        reason_unknown,
        non_response_lines,
    }
}

fn smt_reason_value(joined: &str) -> Option<String> {
    let trimmed = joined.trim_start();
    let rest = trimmed.strip_prefix("(:reason-unknown")?;
    let inner = rest.trim_end().strip_suffix(')')?.trim();
    if inner.is_empty()
        || inner.contains('\n')
        || inner.contains('\r')
        || inner.contains('(')
        || inner.contains(')')
    {
        return None;
    }
    let value = if inner.starts_with('"') {
        decode_quoted_string(inner)?
    } else {
        if inner.split_whitespace().count() != 1 || inner.chars().any(char::is_whitespace) {
            return None;
        }
        inner.to_string()
    };
    SMT_REASON_UNKNOWN_VALUES
        .contains(&value.as_str())
        .then_some(value)
}

fn starts_with_token(line: &str, prefix: &str) -> bool {
    match line.strip_prefix(prefix) {
        Some(rest) => rest
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || c == ')'),
        None => false,
    }
}

/// Consume a balanced parenthesized block beginning on `lines[start]`.
/// Returns `(valid, trimmed_lines, next_index)`. The block is valid only when
/// its parentheses balance to zero and the closing line has no trailing text.
fn take_balanced_block(lines: &[&str], start: usize) -> (bool, Vec<String>, usize) {
    let mut block = Vec::new();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    let mut started = false;
    for (offset, raw) in lines[start..].iter().enumerate() {
        block.push(raw.trim().to_string());
        for (byte_index, ch) in raw.char_indices() {
            if !started {
                if ch.is_whitespace() {
                    continue;
                }
                if ch != '(' {
                    return (false, block, start + offset + 1);
                }
                started = true;
            }
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth < 0 {
                        return (false, block, start + offset + 1);
                    }
                    if depth == 0 {
                        let rest = &raw[byte_index + ch.len_utf8()..];
                        let valid = !in_string && rest.trim().is_empty();
                        return (valid, block, start + offset + 1);
                    }
                }
                _ => {}
            }
        }
    }
    (false, block, lines.len())
}

fn smt_status_token(token: &str) -> Option<&str> {
    match token {
        "sat" | "unsat" | "unknown" | "unsupported" => Some(token),
        _ => None,
    }
}

fn record_smt_token(
    token: &str,
    status: &mut Option<ExecutionStatus>,
    statuses: &mut Vec<ExecutionStatus>,
    error_lines: &mut Vec<String>,
) {
    let parsed = match token {
        "sat" => ExecutionStatus::Sat,
        "unsat" => ExecutionStatus::Unsat,
        "unknown" | "unsupported" => ExecutionStatus::Unknown,
        _ => return,
    };
    if status.is_none() {
        *status = Some(parsed);
    }
    statuses.push(parsed);
    if token == "unsupported" {
        error_lines.push("solver reported unsupported".to_string());
    }
}

fn is_smt_error_line(trimmed: &str) -> bool {
    if trimmed.starts_with("error") {
        return true;
    }
    if let Some(rest) = trimmed.strip_prefix('(') {
        return rest.trim_start().starts_with("error");
    }
    false
}

/// Parse the first SMT solver status token from stdout.
pub fn parse_smt_status(stdout: &str) -> Option<ExecutionStatus> {
    parse_smt_output(stdout, "").status
}

impl LeanOutput {
    /// Number of error diagnostics plus malformed JSON records; a malformed
    /// `{`-line counts as an error.
    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == "error")
            .count()
            + self.malformed_lines.len()
    }

    /// Number of lines that started with `{` but were not one complete
    /// top-level diagnostic record.
    pub fn malformed_count(&self) -> usize {
        self.malformed_lines.len()
    }

    pub fn theorem_diagnostics<'a>(&'a self, theorem: &LeanTheorem) -> Vec<&'a LeanDiagnostic> {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic_matches_theorem(diagnostic, theorem))
            .collect()
    }

    pub fn has_theorem_failure(&self, theorem: &LeanTheorem) -> bool {
        self.theorem_hits
            .iter()
            .any(|hit| hit == &theorem.theorem_name)
            || self
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic_matches_theorem(diagnostic, theorem))
    }
}

fn diagnostic_matches_theorem(diagnostic: &LeanDiagnostic, theorem: &LeanTheorem) -> bool {
    if !diagnostic.theorem_hits.is_empty() {
        diagnostic
            .theorem_hits
            .iter()
            .any(|hit| hit == &theorem.theorem_name)
    } else {
        diagnostic
            .line
            .is_some_and(|line| theorem.contains_line(line))
    }
}

/// Parse Lean stdout/stderr into structured diagnostics and theorem references.
/// Transcript-wide rules are applied to every line of both streams: any line
/// containing `sorry` is an admission, and any line with an error marker counts
/// as an error even when it does not parse into a diagnostic. A line whose
/// first non-whitespace character is `{` must decode as one complete top-level
/// JSON diagnostic record (`severity` one of `info | warning | error`, both it
/// and `message` top-level strings); otherwise it is malformed and counts as an
/// error.
pub fn parse_lean_output(stdout: &str, stderr: &str) -> LeanOutput {
    let mut diagnostics = Vec::new();
    let mut theorem_hits = Vec::new();
    let mut sorry_count = 0usize;
    let mut malformed_lines = Vec::new();

    for line in stdout.lines().chain(stderr.lines()) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('{') {
            let severity = decode_top_level_string_field(trimmed, "severity");
            let message = decode_top_level_string_field(trimmed, "message");
            let parsed = match (severity, message) {
                (Ok(Some(severity)), Ok(Some(message)))
                    if matches!(severity.as_str(), "info" | "warning" | "error") =>
                {
                    Some((severity, message))
                }
                _ => None,
            };
            let Some((severity, message)) = parsed else {
                malformed_lines.push(trimmed.to_string());
                continue;
            };
            if message.to_ascii_lowercase().contains("sorry") {
                sorry_count += 1;
            }
            let hits = extract_theorem_hits(&message);
            theorem_hits.extend(hits.iter().cloned());
            diagnostics.push(LeanDiagnostic {
                file: None,
                line: None,
                column: None,
                severity,
                message,
                theorem_hits: hits,
            });
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("sorry") {
            sorry_count += 1;
        }
        let has_error_marker = lower.contains(": error:") || lower.starts_with("error:");

        if let Some(diagnostic) = parse_lean_diagnostic_line(trimmed) {
            theorem_hits.extend(diagnostic.theorem_hits.iter().cloned());
            let diagnostic_is_error = diagnostic.severity == "error";
            diagnostics.push(diagnostic);
            if has_error_marker && !diagnostic_is_error {
                diagnostics.push(LeanDiagnostic {
                    file: None,
                    line: None,
                    column: None,
                    severity: "error".into(),
                    message: trimmed.to_string(),
                    theorem_hits: extract_theorem_hits(trimmed),
                });
            }
            continue;
        }

        theorem_hits.extend(extract_theorem_hits(trimmed));
        if has_error_marker {
            let synthetic_hits = extract_theorem_hits(trimmed);
            diagnostics.push(LeanDiagnostic {
                file: None,
                line: None,
                column: None,
                severity: "error".into(),
                message: trimmed.to_string(),
                theorem_hits: synthetic_hits,
            });
        }
    }

    theorem_hits.sort();
    theorem_hits.dedup();

    LeanOutput {
        diagnostics,
        theorem_hits,
        sorry_count,
        malformed_lines,
    }
}

fn parse_lean_diagnostic_line(line: &str) -> Option<LeanDiagnostic> {
    let (location, rest) = line.split_once(": ")?;
    let severity = ["error", "warning", "info"]
        .into_iter()
        .find(|severity| rest.starts_with(severity))?;
    let message = rest[severity.len()..]
        .trim_start_matches(':')
        .trim()
        .to_string();
    let theorem_hits = extract_theorem_hits(&message);

    let mut location_parts = location.split(':');
    let file = location_parts.next()?.to_string();
    let line_num = location_parts.next()?.parse().ok();
    let column = location_parts.next()?.parse().ok();

    Some(LeanDiagnostic {
        file: Some(file),
        line: line_num,
        column,
        severity: severity.into(),
        message,
        theorem_hits,
    })
}

fn extract_theorem_hits(text: &str) -> Vec<String> {
    fn normalize(token: &str) -> String {
        token
            .trim_matches(|c: char| matches!(c, '`' | '"' | '\''))
            .trim_end_matches(':')
            .to_string()
    }

    let tokens = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '[' | ']'))
        .map(normalize)
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>();

    let mut hits = Vec::new();

    for window in tokens.windows(2) {
        if let [head, candidate] = window
            && matches!(head.as_str(), "theorem" | "declaration" | "sorry")
            && candidate
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        {
            hits.push(candidate.clone());
        }
    }

    if hits.is_empty() {
        for token in tokens {
            if token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
                && token.contains('_')
            {
                hits.push(token);
            }
        }
    }

    hits.sort();
    hits.dedup();
    hits
}

#[cfg(feature = "std")]
/// How long the version probe keeps retrying an executable the kernel reports
/// as busy, and how long it waits between attempts.
const BUSY_EXECUTABLE_BUDGET: Duration = Duration::from_secs(1);
const BUSY_EXECUTABLE_STEP: Duration = Duration::from_millis(5);

/// Runs `--version` (then `-version`) against `executable` and returns the
/// first line it prints, or `None` when neither probe produces one.
///
/// A file that some process still holds open for writing cannot be executed:
/// `execve` fails with [`std::io::ErrorKind::ExecutableFileBusy`] (`ETXTBSY`).
/// Writing a script and then executing it in one thread is safe by itself, but
/// the descriptor table is shared by every thread of the process, so a
/// concurrent `spawn` in another thread copies it — the write descriptor
/// included — and that copy lives until the child calls `execve`. The write
/// count follows the open file description, so it outlives the writer's
/// `close` for exactly as long as that unrelated child takes to exec. The
/// window is microseconds wide and is real for any multithreaded runner (a
/// test harness, parallel obligations). The probe therefore waits a bounded
/// time for the executable to become runnable instead of reporting no version
/// — and since it precedes every main execution, that wait also covers the
/// main execution of a freshly written executable.
fn probe_backend_version(
    executable: &str,
    working_directory: Option<&str>,
    remaining: Duration,
) -> Option<String> {
    let deadline_at = Instant::now().checked_add(remaining)?;
    let probes = [["--version"], ["-version"]];
    let give_up_at = Instant::now()
        .checked_add(BUSY_EXECUTABLE_BUDGET)
        .map_or(deadline_at, |budget| budget.min(deadline_at));
    for args in probes {
        loop {
            if Instant::now() >= deadline_at {
                return None;
            }
            let mut command = Command::new(executable);
            command.args(args);
            if let Some(dir) = working_directory {
                command.current_dir(dir);
            }
            command.stdout(Stdio::piped()).stderr(Stdio::null());
            match command.spawn() {
                Ok(mut child) => {
                    let capture = StreamCapture::spawn(
                        child
                            .stdout
                            .take()
                            .expect("piped probe stdout handle should be present"),
                    );
                    let status = loop {
                        match child.try_wait() {
                            Ok(Some(status)) => {
                                if Instant::now() >= deadline_at {
                                    let _ = child.kill();
                                    let _ = child.wait();
                                    break None;
                                }
                                break Some(status);
                            }
                            Ok(None) => {
                                let left = deadline_at.saturating_duration_since(Instant::now());
                                if left.is_zero() {
                                    let _ = child.kill();
                                    let _ = child.wait();
                                    break None;
                                }
                                std::thread::sleep(left.min(Duration::from_millis(50)));
                            }
                            Err(_) => {
                                let _ = child.kill();
                                let _ = child.wait();
                                break None;
                            }
                        }
                    };
                    let status = status?;
                    if !capture.wait(deadline_at) {
                        return None;
                    }
                    if status.success() {
                        let bytes = capture.bytes();
                        let text = String::from_utf8_lossy(&bytes).trim().to_string();
                        if !text.is_empty() {
                            return Some(text.lines().next().unwrap_or_default().to_string());
                        }
                    }
                }
                // The executable is being written (or was, microseconds ago):
                // wait for it to become runnable while the budget lasts.
                Err(err) if err.kind() == io::ErrorKind::ExecutableFileBusy => {
                    let now = Instant::now();
                    if now < give_up_at && now < deadline_at {
                        let left = give_up_at.min(deadline_at).saturating_duration_since(now);
                        std::thread::sleep(BUSY_EXECUTABLE_STEP.min(left));
                        continue;
                    }
                }
                Err(_) => {}
            }
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trust::obligation_digest;

    #[test]
    fn snapshot_file_never_reuses_an_existing_file() {
        let digest = "0123456789abcdef";
        let first = snapshot_file(b"bytes", digest, "input.smt2")
            .expect("first snapshot should be written");
        let second = snapshot_file(b"bytes", digest, "input.smt2")
            .expect("second snapshot should be written");
        assert_ne!(second, first, "a snapshot path must never be reused");
        assert_eq!(
            fs::read(&first).expect("first snapshot should remain readable"),
            b"bytes"
        );
        assert_eq!(
            fs::read(&second).expect("second snapshot should be readable"),
            b"bytes"
        );
        let _ = fs::remove_file(&first);
        let _ = fs::remove_file(&second);
    }

    fn sample_plan(kind: CommandKind) -> InvocationPlan {
        InvocationPlan {
            kind,
            executable: "tool".into(),
            args: vec!["input".into()],
            working_directory: None,
            input_files: vec!["input".into()],
            obligation_id: None,
            binding: None,
        }
    }

    #[test]
    fn parses_smt_statuses() {
        assert_eq!(
            parse_smt_status("unsat\n(model ...)"),
            Some(ExecutionStatus::Unsat)
        );
        assert_eq!(parse_smt_status("sat"), Some(ExecutionStatus::Sat));
        assert_eq!(parse_smt_status("unknown"), Some(ExecutionStatus::Unknown));
        assert_eq!(parse_smt_status("noise"), None);

        let parsed = parse_smt_output("sat\n(model\n  (define-fun x () Int 1)\n)", "");
        assert_eq!(parsed.status, Some(ExecutionStatus::Sat));
        assert!(parsed.model.as_deref().unwrap().contains("define-fun x"));

        let parsed = parse_smt_output("unknown\n(:reason-unknown \"incomplete\")", "");
        assert_eq!(parsed.reason_unknown.as_deref(), Some("incomplete"));
    }

    #[test]
    fn dry_runner_returns_dry_run_result() {
        let result = DryRunner.run(&sample_plan(CommandKind::Lean));
        assert_eq!(result.status, ExecutionStatus::DryRun);
        assert!(result.stdout.contains("tool input"));
    }

    #[test]
    fn successful_smt_result_can_yield_certificate() {
        let obligation = Obligation::associativity(
            "sum_assoc",
            crate::Origin::new("karpal-core", "Semigroup for i32"),
            crate::Sort::Int,
            "combine",
        );
        let plan = sample_plan(CommandKind::Smt).bound(crate::command::PlanBinding::for_statement(
            CommandKind::Smt,
            0,
            obligation_digest(&obligation),
            vec!["artifact-digest-under-test".into()],
        ));
        let result = ExecutionResult {
            plan,
            status: ExecutionStatus::Unsat,
            stdout: "unsat".into(),
            stderr: String::new(),
            exit_code: Some(0),
            backend_version: Some("Z3 4.13.0".into()),
            smt_output: Some(parse_smt_output("unsat", "")),
            lean_output: None,
            artifact_digest_at_execution: Some("artifact-digest-under-test".into()),
            output_truncated: false,
        };
        let cert = result
            .certificate_for(0, &obligation)
            .expect("bound statement should not error")
            .expect("successful result should yield certificate");
        assert_eq!(cert.backend, "smtlib2");
        assert_eq!(cert.artifact_path.as_deref(), Some("input"));
        assert_eq!(cert.backend_version.as_deref(), Some("Z3 4.13.0"));
    }

    #[test]
    fn verification_policy_is_backend_specific() {
        assert!(VerificationPolicy::for_kind(CommandKind::Smt).accepts(ExecutionStatus::Unsat));
        assert!(!VerificationPolicy::for_kind(CommandKind::Smt).accepts(ExecutionStatus::Success));
        assert!(VerificationPolicy::for_kind(CommandKind::Lean).accepts(ExecutionStatus::Success));
        assert!(!VerificationPolicy::for_kind(CommandKind::Lean).accepts(ExecutionStatus::Unsat));
        assert!(VerificationPolicy::for_kind(CommandKind::Kani).accepts(ExecutionStatus::Success));
        assert!(!VerificationPolicy::for_kind(CommandKind::Kani).accepts(ExecutionStatus::Unsat));
        assert_eq!(
            VerificationPolicy::for_kind(CommandKind::Kani).witness_suffix,
            "ok"
        );
    }

    #[test]
    fn parses_lean_diagnostics_and_theorem_hits() {
        let parsed = parse_lean_output(
            "",
            "lean/KarpalVerify.lean:7:2: error: unsolved goals in theorem associativity\nlean/KarpalVerify.lean:12:4: warning: declaration uses sorry: left_inverse",
        );

        assert_eq!(parsed.error_count(), 1);
        assert_eq!(parsed.diagnostics.len(), 2);
        assert_eq!(parsed.diagnostics[0].line, Some(7));
        assert_eq!(
            parsed.diagnostics[0].theorem_hits,
            vec!["associativity".to_string()]
        );
        let associativity = LeanTheorem {
            obligation_name: "associativity".into(),
            theorem_name: "associativity".into(),
            property: "karpal_proof::IsAssociative".into(),
            origin_summary: "demo".into(),
            declaration_start_line: 7,
            declaration_end_line: 8,
        };
        let left_inverse = LeanTheorem {
            obligation_name: "left_inverse".into(),
            theorem_name: "left_inverse".into(),
            property: "karpal_proof::HasLeftInverse".into(),
            origin_summary: "demo".into(),
            declaration_start_line: 12,
            declaration_end_line: 13,
        };

        assert!(parsed.theorem_hits.iter().any(|hit| hit == "associativity"));
        assert!(parsed.theorem_hits.iter().any(|hit| hit == "left_inverse"));
        assert_eq!(parsed.theorem_diagnostics(&associativity).len(), 1);
        assert!(parsed.has_theorem_failure(&left_inverse));
    }

    #[test]
    fn theorem_location_matching_falls_back_to_line_spans() {
        let parsed = parse_lean_output(
            "",
            "lean/KarpalVerify.lean:10:2: error: type mismatch\nlean/KarpalVerify.lean:18:2: warning: declaration uses sorry",
        );
        let theorem = LeanTheorem {
            obligation_name: "left_distributivity".into(),
            theorem_name: "left_distributivity".into(),
            property: "karpal_proof::IsLeftDistributive".into(),
            origin_summary: "demo".into(),
            declaration_start_line: 9,
            declaration_end_line: 11,
        };
        let other = LeanTheorem {
            obligation_name: "right_distributivity".into(),
            theorem_name: "right_distributivity".into(),
            property: "karpal_proof::IsRightDistributive".into(),
            origin_summary: "demo".into(),
            declaration_start_line: 14,
            declaration_end_line: 16,
        };

        assert_eq!(parsed.theorem_diagnostics(&theorem).len(), 1);
        assert!(parsed.has_theorem_failure(&theorem));
        assert!(!parsed.has_theorem_failure(&other));
    }
}
