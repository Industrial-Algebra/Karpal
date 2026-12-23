// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::{
    Certificate, CommandKind, InvocationPlan, LeanCertificate, LeanTheorem, Obligation,
    SmtCertificate, TrustError, VerificationBackend,
    json::{
        JsonRecordError, JsonTranscriptPolicy, decode_quoted_string,
        decode_top_level_string_fields_with_policy,
    },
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
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(not(feature = "std"))]
use alloc::{collections::BTreeSet, string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{collections::BTreeSet, string::String, vec::Vec};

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
    /// Parser-level hits that came from standalone non-diagnostic lines,
    /// preserved separately from hits owned by located diagnostics so an
    /// out-of-span diagnostic cannot erase independent standalone evidence.
    pub standalone_theorem_hits: Vec<String>,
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

/// The ten public inspection fields of an [`ExecutionResult`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResultFields {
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

/// Whether an observed execution is an actual checking invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionAuthority {
    /// The result was observed but does not satisfy the checking-invocation
    /// invariant; it can be inspected but never certifies or promotes.
    ObservedOnly,
    /// An actual bound checking invocation whose original plan, validated
    /// role grammar, staged retained bytes, complete capture and genuine
    /// checking outcome were established by the runner.
    CheckingInvocation,
}

/// Private administrative refusal metadata; visible only through
/// [`ExecutionResult::rejection_reason`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExecutionRejection {
    ForeignPlan,
    WrongSubject(String),
}

impl ExecutionRejection {
    fn reason(&self) -> &str {
        match self {
            Self::ForeignPlan => "foreign plan",
            Self::WrongSubject(reason) => reason.as_str(),
        }
    }
}

/// Complete structural snapshot of all ten public inspection fields.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ObservedExecution {
    fields: ExecutionResultFields,
}

impl ObservedExecution {
    fn from_fields(fields: &ExecutionResultFields) -> Self {
        Self {
            fields: fields.clone(),
        }
    }

    fn matches(&self, result: &ExecutionResult) -> bool {
        let fields = &self.fields;
        fields.plan == result.plan
            && fields.status == result.status
            && fields.stdout == result.stdout
            && fields.stderr == result.stderr
            && fields.exit_code == result.exit_code
            && fields.backend_version == result.backend_version
            && fields.smt_output == result.smt_output
            && fields.lean_output == result.lean_output
            && fields.artifact_digest_at_execution == result.artifact_digest_at_execution
            && fields.output_truncated == result.output_truncated
    }
}

/// Result captured from a verifier invocation.
///
/// The ten inspection fields stay public, but the structural observation
/// receipt, checking authority and private rejection are private and cannot be
/// constructed or accessed directly from outside the crate.
///
/// A direct struct literal is rejected:
///
/// ```compile_fail
/// use karpal_verify::{CommandKind, ExecutionResult, ExecutionStatus, InvocationPlan};
/// let plan = InvocationPlan {
///     kind: CommandKind::Smt,
///     executable: "tool".into(),
///     args: Vec::new(),
///     working_directory: None,
///     input_files: Vec::new(),
///     obligation_id: None,
///     binding: None,
/// };
/// let _ = ExecutionResult {
///     plan,
///     status: ExecutionStatus::Unsat,
///     stdout: String::new(),
///     stderr: String::new(),
///     exit_code: Some(0),
///     backend_version: None,
///     smt_output: None,
///     lean_output: None,
///     artifact_digest_at_execution: None,
///     output_truncated: false,
/// };
/// ```
///
/// A struct-update expression is rejected too because the private fields
/// cannot be supplied:
///
/// ```compile_fail
/// use karpal_verify::{
///     CommandKind, ExecutionResult, ExecutionResultFields, ExecutionStatus,
///     InvocationPlan,
/// };
/// let plan = InvocationPlan {
///     kind: CommandKind::Smt,
///     executable: "tool".into(),
///     args: Vec::new(),
///     working_directory: None,
///     input_files: Vec::new(),
///     obligation_id: None,
///     binding: None,
/// };
/// let other = ExecutionResult::from_fields(ExecutionResultFields {
///     plan,
///     status: ExecutionStatus::Unsat,
///     stdout: String::new(),
///     stderr: String::new(),
///     exit_code: Some(0),
///     backend_version: None,
///     smt_output: None,
///     lean_output: None,
///     artifact_digest_at_execution: None,
///     output_truncated: false,
/// });
/// let _ = ExecutionResult {
///     status: ExecutionStatus::Failure,
///     ..other
/// };
/// ```
///
/// Private receipt and rejection fields cannot be read:
///
/// ```compile_fail
/// use karpal_verify::{CommandKind, ExecutionResult, ExecutionResultFields, ExecutionStatus, InvocationPlan};
/// let plan = InvocationPlan {
///     kind: CommandKind::Smt,
///     executable: "tool".into(),
///     args: Vec::new(),
///     working_directory: None,
///     input_files: Vec::new(),
///     obligation_id: None,
///     binding: None,
/// };
/// let result = ExecutionResult::from_fields(ExecutionResultFields {
///     plan,
///     status: ExecutionStatus::Unsat,
///     stdout: String::new(),
///     stderr: String::new(),
///     exit_code: Some(0),
///     backend_version: None,
///     smt_output: None,
///     lean_output: None,
///     artifact_digest_at_execution: None,
///     output_truncated: false,
/// });
/// let _ = result.observation;
/// ```
///
/// ```compile_fail
/// use karpal_verify::{CommandKind, ExecutionResult, ExecutionResultFields, ExecutionStatus, InvocationPlan};
/// let plan = InvocationPlan {
///     kind: CommandKind::Smt,
///     executable: "tool".into(),
///     args: Vec::new(),
///     working_directory: None,
///     input_files: Vec::new(),
///     obligation_id: None,
///     binding: None,
/// };
/// let result = ExecutionResult::from_fields(ExecutionResultFields {
///     plan,
///     status: ExecutionStatus::Unsat,
///     stdout: String::new(),
///     stderr: String::new(),
///     exit_code: Some(0),
///     backend_version: None,
///     smt_output: None,
///     lean_output: None,
///     artifact_digest_at_execution: None,
///     output_truncated: false,
/// });
/// let _ = result.rejection;
/// ```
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
    observation: Option<ObservedExecution>,
    authority: ExecutionAuthority,
    rejection: Option<ExecutionRejection>,
}

impl ExecutionResult {
    /// Safe constructor for parser checks, dry/negative/serialization fixtures
    /// and caller data. The result is unobserved and `ObservedOnly`, so it can
    /// never certify or promote.
    pub fn from_fields(fields: ExecutionResultFields) -> Self {
        Self {
            plan: fields.plan,
            status: fields.status,
            stdout: fields.stdout,
            stderr: fields.stderr,
            exit_code: fields.exit_code,
            backend_version: fields.backend_version,
            smt_output: fields.smt_output,
            lean_output: fields.lean_output,
            artifact_digest_at_execution: fields.artifact_digest_at_execution,
            output_truncated: fields.output_truncated,
            observation: None,
            authority: ExecutionAuthority::ObservedOnly,
            rejection: None,
        }
    }

    /// Construct an observed result with a complete structural receipt.
    ///
    /// # Safety
    ///
    /// All ten fields must faithfully represent the runner's actual
    /// observation and decision, including synthetic errors and capture
    /// transformations. `CheckingInvocation` additionally requires U26's
    /// exact internal invariant: the original bound plan is retained, the
    /// exact role grammar was validated, the retained bytes were staged, no
    /// truncation or expiry occurred, and the outcome is a genuine checking
    /// outcome. It is not a claim about arbitrary executables or future paths.
    ///
    /// Calling this without `unsafe` is rejected:
    ///
    /// ```compile_fail
    /// use karpal_verify::{
    ///     CommandKind, ExecutionAuthority, ExecutionResult,
    ///     ExecutionResultFields, ExecutionStatus, InvocationPlan,
    /// };
    /// let plan = InvocationPlan {
    ///     kind: CommandKind::Smt,
    ///     executable: "tool".into(),
    ///     args: Vec::new(),
    ///     working_directory: None,
    ///     input_files: Vec::new(),
    ///     obligation_id: None,
    ///     binding: None,
    /// };
    /// let fields = ExecutionResultFields {
    ///     plan,
    ///     status: ExecutionStatus::Unsat,
    ///     stdout: String::new(),
    ///     stderr: String::new(),
    ///     exit_code: Some(0),
    ///     backend_version: None,
    ///     smt_output: None,
    ///     lean_output: None,
    ///     artifact_digest_at_execution: None,
    ///     output_truncated: false,
    /// };
    /// let _ = ExecutionResult::from_observed_fields(fields, ExecutionAuthority::ObservedOnly);
    /// ```
    pub unsafe fn from_observed_fields(
        fields: ExecutionResultFields,
        authority: ExecutionAuthority,
    ) -> Self {
        let observation = Some(ObservedExecution::from_fields(&fields));
        Self {
            plan: fields.plan,
            status: fields.status,
            stdout: fields.stdout,
            stderr: fields.stderr,
            exit_code: fields.exit_code,
            backend_version: fields.backend_version,
            smt_output: fields.smt_output,
            lean_output: fields.lean_output,
            artifact_digest_at_execution: fields.artifact_digest_at_execution,
            output_truncated: fields.output_truncated,
            observation,
            authority,
            rejection: None,
        }
    }

    fn current_fields(&self) -> ExecutionResultFields {
        ExecutionResultFields {
            plan: self.plan.clone(),
            status: self.status,
            stdout: self.stdout.clone(),
            stderr: self.stderr.clone(),
            exit_code: self.exit_code,
            backend_version: self.backend_version.clone(),
            smt_output: self.smt_output.clone(),
            lean_output: self.lean_output.clone(),
            artifact_digest_at_execution: self.artifact_digest_at_execution.clone(),
            output_truncated: self.output_truncated,
        }
    }

    /// Read-only snapshot of all ten public inspection fields.
    pub fn fields(&self) -> ExecutionResultFields {
        self.current_fields()
    }

    /// Whether a complete structural observation receipt is present.
    pub fn is_observed(&self) -> bool {
        self.observation.is_some()
    }

    /// Whether an observation receipt is present and equals the current
    /// public fields. Unobserved results return `false`.
    pub fn observation_matches(&self) -> bool {
        self.observation
            .as_ref()
            .is_some_and(|observation| observation.matches(self))
    }

    /// The authority carried by this result.
    pub fn authority(&self) -> ExecutionAuthority {
        self.authority
    }

    /// The private administrative refusal reason, if one was attached.
    pub fn rejection_reason(&self) -> Option<&str> {
        self.rejection.as_ref().map(ExecutionRejection::reason)
    }

    pub(crate) fn with_rejection(mut self, rejection: ExecutionRejection) -> Self {
        if self.rejection.is_none() {
            self.rejection = Some(rejection);
        }
        self
    }

    fn original_plan(&self) -> &InvocationPlan {
        self.observation
            .as_ref()
            .map_or(&self.plan, |observation| &observation.fields.plan)
    }

    pub(crate) fn for_requested_plan(self, plan: &InvocationPlan) -> Self {
        if self.original_plan() != plan {
            return self.with_rejection(ExecutionRejection::ForeignPlan);
        }
        self
    }

    pub fn verification_policy(&self) -> VerificationPolicy {
        VerificationPolicy::for_kind(self.plan.kind)
    }

    pub fn is_success(&self) -> bool {
        self.verification_policy().accepts(self.status)
    }

    pub fn is_trusted_success(&self) -> bool {
        if self.is_observed() && !self.observation_matches() {
            return false;
        }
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
        if let Some(rejection) = &self.rejection {
            return Err(TrustError::Rejected {
                reason: rejection.reason().to_string(),
            });
        }
        if !self.is_observed() {
            return Err(TrustError::Unobserved);
        }
        if !self.observation_matches() {
            return Err(TrustError::ExecutionChanged);
        }
        let Some(binding) = &self.plan.binding else {
            return Err(TrustError::Unbound);
        };
        if self.authority != ExecutionAuthority::CheckingInvocation {
            return Err(TrustError::NotChecking);
        }
        if binding.backend() != self.plan.kind {
            return Err(TrustError::Mismatch {
                expected: format!("{:?}", binding.backend()),
                found: Some(format!("{:?}", self.plan.kind)),
            });
        }
        validate_direct_identity(&self.plan, binding, position)?;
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
}

/// Administrative position and module identity checks shared by direct
/// certificate issuance and the report's mirrored consumer.
pub(crate) fn validate_direct_identity(
    plan: &InvocationPlan,
    binding: &crate::PlanBinding,
    position: usize,
) -> Result<(), TrustError> {
    match plan.kind {
        CommandKind::Smt | CommandKind::Kani => {
            if binding.position() != Some(position) || plan.obligation_id != Some(position) {
                return Err(TrustError::Mismatch {
                    expected: format!("position {position}"),
                    found: Some(format!(
                        "binding position {:?}, obligation id {:?}",
                        binding.position(),
                        plan.obligation_id
                    )),
                });
            }
        }
        CommandKind::Lean => {
            if binding.position().is_some() || plan.obligation_id.is_some() {
                return Err(TrustError::Mismatch {
                    expected: "position None".into(),
                    found: Some(format!(
                        "binding position {:?}, obligation id {:?}",
                        binding.position(),
                        plan.obligation_id
                    )),
                });
            }
            let actual_inputs = plan.input_files.join(", ");
            let actual_operand = plan.args.last().map(String::as_str).unwrap_or("<none>");
            let Some(module_name) = binding.module() else {
                return Err(TrustError::Mismatch {
                    expected: "module name (none)".into(),
                    found: Some(format!(
                        "module name; missing binding module identity; input {actual_inputs}; operand {actual_operand}"
                    )),
                });
            };
            crate::report::validate_module_path_and_operand(plan, binding, module_name, None)
                .map_err(|reason| TrustError::Mismatch {
                    expected: format!("module name {module_name}"),
                    found: Some(format!(
                        "{reason}; input {actual_inputs}; operand {actual_operand}"
                    )),
                })?;
        }
    }
    Ok(())
}

/// Runner abstraction for dry-run and local-process verification.
pub trait VerifierRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult;

    fn run_all(&self, plans: &[InvocationPlan]) -> Vec<ExecutionResult> {
        plans
            .iter()
            .map(|plan| self.run(plan).for_requested_plan(plan))
            .collect()
    }
}

/// Dry-run runner that never spawns processes.
pub struct DryRunner;

impl VerifierRunner for DryRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        ExecutionResult::from_fields(ExecutionResultFields {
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
        })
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
struct OwnedFileGuard {
    path: PathBuf,
}

#[cfg(feature = "std")]
impl Drop for OwnedFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(feature = "std")]
struct OwnedDirGuard {
    path: PathBuf,
}

#[cfg(feature = "std")]
impl Drop for OwnedDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(feature = "std")]
type AfterClassificationHook = Box<dyn FnMut(Instant) -> Option<Instant>>;
#[cfg(feature = "std")]
type ArgumentsHook = Box<dyn FnMut(&mut Vec<String>)>;
#[cfg(feature = "std")]
type DeadlineHook = Box<dyn FnMut(Instant)>;
#[cfg(feature = "std")]
type UnitHook = Box<dyn FnMut()>;

#[cfg(feature = "std")]
#[derive(Default)]
struct RunHooks {
    after_classification: Option<AfterClassificationHook>,
    after_cache: Option<AfterClassificationHook>,
    after_substitution: Option<ArgumentsHook>,
    on_original_deadline: Option<DeadlineHook>,
    on_probe_deadline: Option<DeadlineHook>,
    before_probe: Option<UnitHook>,
    forced_final_now: Option<Instant>,
    fail_snapshot_write: bool,
    fail_probe_root: bool,
    fail_stage_root: bool,
    fail_stage_write: bool,
    temp_directory: Option<PathBuf>,
    forced_stem: Option<String>,
    stdout_capture_override: Option<Box<dyn Read + Send>>,
    stderr_capture_override: Option<Box<dyn Read + Send>>,
}

#[cfg(feature = "std")]
static UNIQUE_COUNTER: AtomicUsize = AtomicUsize::new(0);

#[cfg(feature = "std")]
fn resolve_temp_base(temp: &Path) -> Result<PathBuf, String> {
    if temp.to_str().is_none() {
        return Err("snapshot path is not valid UTF-8".into());
    }
    let absolute = if temp.is_absolute() {
        temp.to_path_buf()
    } else {
        let cwd = std::env::current_dir().map_err(|error| error.to_string())?;
        cwd.join(temp)
    };
    fs::canonicalize(&absolute).map_err(|error| error.to_string())
}

#[cfg(feature = "std")]
fn resolved_temp_directory() -> Result<PathBuf, String> {
    let temp = std::env::temp_dir();
    resolve_temp_base(&temp)
}

#[cfg(feature = "std")]
fn ensure_representable_temp(temp: &Path) -> Result<(), String> {
    if temp.to_str().is_none() {
        return Err("snapshot path is not valid UTF-8".into());
    }
    Ok(())
}

#[cfg(feature = "std")]
fn unique_stem(tag: &str, digest_prefix: &str) -> String {
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let counter = UNIQUE_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("karpal-verify-{tag}-{pid}-{nanos}-{counter}-{digest_prefix}")
}

#[cfg(feature = "std")]
fn create_owned_directory_in(
    base: &Path,
    tag: &str,
    digest_prefix: &str,
    forced_stem: Option<&str>,
    controlled_failure: bool,
) -> Result<(PathBuf, OwnedDirGuard), String> {
    let stem = match forced_stem {
        Some(stem) => stem.to_string(),
        None => unique_stem(tag, digest_prefix),
    };
    let mut nonce = 0u32;
    loop {
        let name = if nonce == 0 {
            stem.clone()
        } else {
            format!("{stem}-{nonce}")
        };
        let path = base.join(name);
        if path.to_str().is_none() {
            return Err("snapshot path is not valid UTF-8".into());
        }
        match fs::create_dir(&path) {
            Ok(()) => {
                let guard = OwnedDirGuard { path: path.clone() };
                if controlled_failure {
                    return Err("controlled staging root failure".into());
                }
                return Ok((path, guard));
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                nonce += 1;
                if nonce > 64 {
                    return Err(format!("staging path collision for {}", path.display()));
                }
            }
            Err(error) => return Err(error.to_string()),
        }
    }
}

#[cfg(feature = "std")]
fn create_snapshot_file_in(
    directory: &Path,
    bytes: &[u8],
    digest: &str,
    input: &str,
    hooks: &mut RunHooks,
) -> Result<(PathBuf, OwnedFileGuard), String> {
    let extension = Path::new(input)
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| !extension.is_empty());
    let prefix = &digest[..digest.len().min(16)];
    let stem = match hooks.forced_stem.as_deref() {
        Some(stem) => stem.to_string(),
        None => unique_stem("snapshot", prefix),
    };
    let mut nonce = 0u32;
    loop {
        let name = if nonce == 0 {
            stem.clone()
        } else {
            format!("{stem}-{nonce}")
        };
        let file_name = match extension {
            Some(extension) => format!("{name}.{extension}"),
            None => name,
        };
        let path = directory.join(file_name);
        if path.to_str().is_none() {
            return Err("snapshot path is not valid UTF-8".into());
        }
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                let guard = OwnedFileGuard { path: path.clone() };
                if hooks.fail_snapshot_write {
                    return Err("controlled snapshot write failure".into());
                }
                if let Err(error) = file.write_all(bytes) {
                    return Err(format!("snapshot write failed: {error}"));
                }
                return Ok((path, guard));
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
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
fn write_staged_file(
    path: &Path,
    bytes: &[u8],
    hooks: &mut RunHooks,
) -> Result<OwnedFileGuard, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("staging failed: {error}"))?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("staging failed: {error}"))?;
    let guard = OwnedFileGuard {
        path: path.to_path_buf(),
    };
    if hooks.fail_stage_write {
        return Err("controlled staging write failure".into());
    }
    file.write_all(bytes)
        .map_err(|error| format!("staging write failed: {error}"))?;
    Ok(guard)
}

#[cfg(feature = "std")]
enum BoundShape {
    Smt {
        flag: bool,
    },
    Kani {
        selector: String,
    },
    LeanDirect,
    LakeEnv {
        lean_executable: String,
        relative_module: String,
    },
}

#[cfg(feature = "std")]
fn invocation_error_reason(error: crate::InvocationError) -> String {
    match error {
        crate::InvocationError::UnsupportedArguments { reason } => reason,
        other => other.to_string(),
    }
}

#[cfg(feature = "std")]
fn normalize_plan_path(path: &Path, role: &str) -> Result<PathBuf, String> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                return Err(format!("{role} contains a .. component"));
            }
            std::path::Component::RootDir
            | std::path::Component::Prefix(_)
            | std::path::Component::Normal(_) => normalized.push(component.as_os_str()),
        }
    }
    Ok(normalized)
}

#[cfg(feature = "std")]
fn validate_original_invocation(
    plan: &InvocationPlan,
    binding: &crate::PlanBinding,
) -> Result<BoundShape, String> {
    if binding.backend() != plan.kind {
        return Err("binding backend does not match the plan kind".into());
    }
    match plan.kind {
        CommandKind::Smt => {
            crate::command::validate_executable_string(&plan.executable, "SMT")
                .map_err(invocation_error_reason)?;
            if binding.driver().is_some() || binding.selector().is_some() {
                return Err("SMT binding carries a Lean driver or Kani selector".into());
            }
            if plan.input_files.len() != 1 {
                return Err("SMT requires exactly one checked input".into());
            }
            let flag = match plan.args.as_slice() {
                [arg]
                    if argument_names_input(
                        arg,
                        &plan.input_files[0],
                        plan.working_directory.as_deref(),
                    ) =>
                {
                    false
                }
                [first, arg]
                    if first == "-smt2"
                        && argument_names_input(
                            arg,
                            &plan.input_files[0],
                            plan.working_directory.as_deref(),
                        ) =>
                {
                    true
                }
                _ => {
                    return Err(
                        "SMT accepts only the optional -smt2 flag before the checked input".into(),
                    );
                }
            };
            Ok(BoundShape::Smt { flag })
        }
        CommandKind::Kani => {
            crate::command::validate_executable_string(&plan.executable, "Kani")
                .map_err(invocation_error_reason)?;
            if binding.driver().is_some() {
                return Err("Kani binding carries a Lean driver".into());
            }
            let Some(binding_selector) = binding.selector() else {
                return Err("Kani binding is missing its selector".into());
            };
            if plan.input_files.len() != 1 {
                return Err("Kani requires exactly one checked input".into());
            }
            let [flag, selector, operand] = plan.args.as_slice() else {
                return Err("Kani requires --harness <selector> <checked input>".into());
            };
            if flag != "--harness" {
                return Err("Kani requires --harness <selector> <checked input>".into());
            }
            crate::command::validate_kani_selector(selector)?;
            if selector != binding_selector {
                return Err("Kani selector does not match the binding".into());
            }
            if !argument_names_input(
                operand,
                &plan.input_files[0],
                plan.working_directory.as_deref(),
            ) {
                return Err("Kani final operand is not the checked input".into());
            }
            Ok(BoundShape::Kani {
                selector: selector.clone(),
            })
        }
        CommandKind::Lean => {
            if binding.selector().is_some() {
                return Err("Lean binding carries a Kani selector".into());
            }
            match binding.driver() {
                Some(crate::LeanDriver::Direct) => {
                    crate::command::validate_executable_string(&plan.executable, "Lean")
                        .map_err(invocation_error_reason)?;
                    if plan.input_files.len() != 1 {
                        return Err("Lean Direct requires exactly one checked input".into());
                    }
                    let [operand] = plan.args.as_slice() else {
                        return Err("Lean Direct accepts only the checked input".into());
                    };
                    if !argument_names_input(
                        operand,
                        &plan.input_files[0],
                        plan.working_directory.as_deref(),
                    ) {
                        return Err("Lean Direct final operand is not the checked input".into());
                    }
                    Ok(BoundShape::LeanDirect)
                }
                Some(crate::LeanDriver::LakeEnv) => {
                    crate::command::validate_executable_string(&plan.executable, "Lake")
                        .map_err(invocation_error_reason)?;
                    if plan.input_files.len() != 3 {
                        return Err(
                            "LakeEnv requires module, lakefile and lean-toolchain inputs in order"
                                .into(),
                        );
                    }
                    let [env, lean_executable, relative_module] = plan.args.as_slice() else {
                        return Err(
                            "LakeEnv requires env <lean_executable> <relative_module>".into()
                        );
                    };
                    if env != "env" {
                        return Err(
                            "LakeEnv requires env <lean_executable> <relative_module>".into()
                        );
                    }
                    crate::command::validate_executable_string(lean_executable, "Lean")
                        .map_err(invocation_error_reason)?;
                    let relative = Path::new(relative_module);
                    crate::command::validate_relative_lean_module(relative)
                        .map_err(invocation_error_reason)?;
                    let Some(cwd) = plan.working_directory.as_deref() else {
                        return Err("LakeEnv requires a project working directory".into());
                    };
                    if cwd.is_empty() {
                        return Err("LakeEnv working directory is empty".into());
                    }
                    if crate::command::path_has_raw_component(Path::new(cwd), ".") {
                        return Err("LakeEnv working directory contains a . component".into());
                    }
                    for (label, value) in [
                        ("module input", plan.input_files[0].as_str()),
                        ("lakefile input", plan.input_files[1].as_str()),
                        ("toolchain input", plan.input_files[2].as_str()),
                    ] {
                        if crate::command::path_has_raw_component(Path::new(value), ".") {
                            return Err(format!("LakeEnv {label} contains a . component"));
                        }
                    }
                    let cwd_normalized = normalize_plan_path(Path::new(cwd), "working directory")?;
                    let module_normalized =
                        normalize_plan_path(Path::new(&plan.input_files[0]), "module input")?;
                    let expected_module = normalize_plan_path(
                        &cwd_normalized.join(relative),
                        "relative module operand",
                    )?;
                    if module_normalized != expected_module {
                        return Err(
                            "LakeEnv working directory, module input and relative operand do not describe one contained project"
                                .into(),
                        );
                    }
                    let expected_lakefile = normalize_plan_path(
                        &cwd_normalized.join("lakefile.lean"),
                        "lakefile input",
                    )?;
                    let lakefile_normalized =
                        normalize_plan_path(Path::new(&plan.input_files[1]), "lakefile input")?;
                    if lakefile_normalized != expected_lakefile {
                        return Err(
                            "LakeEnv lakefile input does not correspond to the project root".into(),
                        );
                    }
                    let expected_toolchain = normalize_plan_path(
                        &cwd_normalized.join("lean-toolchain"),
                        "toolchain input",
                    )?;
                    let toolchain_normalized =
                        normalize_plan_path(Path::new(&plan.input_files[2]), "toolchain input")?;
                    if toolchain_normalized != expected_toolchain {
                        return Err(
                            "LakeEnv toolchain input does not correspond to the project root"
                                .into(),
                        );
                    }
                    Ok(BoundShape::LakeEnv {
                        lean_executable: lean_executable.clone(),
                        relative_module: relative_module.clone(),
                    })
                }
                Some(crate::LeanDriver::LakeBuild) => {
                    Err("LakeBuild is not a bindable Lean driver".into())
                }
                None => Err("Lean binding is missing its driver".into()),
            }
        }
    }
}

#[cfg(feature = "std")]
fn validate_execution_arguments(
    shape: &BoundShape,
    arguments: &[String],
    snapshot: Option<&str>,
    check_root: Option<&Path>,
    staged_module: Option<&Path>,
) -> Result<(), String> {
    match shape {
        BoundShape::Smt { flag } => {
            let snapshot = snapshot.ok_or_else(|| "missing staged SMT snapshot".to_string())?;
            let admitted = if *flag {
                arguments.len() == 2 && arguments[0] == "-smt2" && arguments[1] == snapshot
            } else {
                arguments.len() == 1 && arguments[0] == snapshot
            };
            if !admitted {
                return Err("execution arguments do not match the admitted SMT production".into());
            }
            Ok(())
        }
        BoundShape::Kani { selector } => {
            let snapshot = snapshot.ok_or_else(|| "missing staged Kani snapshot".to_string())?;
            if arguments.len() != 3
                || arguments[0] != "--harness"
                || arguments[1] != *selector
                || arguments[2] != snapshot
            {
                return Err("execution arguments do not match the admitted Kani production".into());
            }
            Ok(())
        }
        BoundShape::LeanDirect => {
            let snapshot = snapshot.ok_or_else(|| "missing staged Lean snapshot".to_string())?;
            if arguments.len() != 1 || arguments[0] != snapshot {
                return Err(
                    "execution arguments do not match the admitted Lean Direct production".into(),
                );
            }
            Ok(())
        }
        BoundShape::LakeEnv {
            lean_executable,
            relative_module,
        } => {
            let root = check_root.ok_or_else(|| "missing staged LakeEnv root".to_string())?;
            let module =
                staged_module.ok_or_else(|| "missing staged LakeEnv module".to_string())?;
            if arguments.len() != 3
                || arguments[0] != "env"
                || arguments[1] != *lean_executable
                || arguments[2] != *relative_module
            {
                return Err(
                    "execution arguments do not match the admitted LakeEnv production".into(),
                );
            }
            let resolved = normalize_plan_path(
                &root.join(Path::new(&arguments[2])),
                "staged module operand",
            )?;
            let expected = normalize_plan_path(module, "staged module")?;
            if resolved != expected {
                return Err(
                    "execution final operand does not identify the owned staged module".into(),
                );
            }
            Ok(())
        }
    }
}

#[cfg(feature = "std")]
fn precheck_bound_invocation_shape(
    plan: &InvocationPlan,
    binding: &crate::PlanBinding,
) -> Result<(), String> {
    if binding.backend() != plan.kind {
        return Err("binding backend does not match the plan kind".into());
    }
    let (expected_inputs, cardinality_reason) = match plan.kind {
        CommandKind::Smt => {
            if binding.driver().is_some() || binding.selector().is_some() {
                return Err("SMT binding carries a Lean driver or Kani selector".into());
            }
            (1, "SMT requires exactly one checked input")
        }
        CommandKind::Kani => {
            if binding.driver().is_some() {
                return Err("Kani binding carries a Lean driver".into());
            }
            if binding.selector().is_none() {
                return Err("Kani binding is missing its selector".into());
            }
            (1, "Kani requires exactly one checked input")
        }
        CommandKind::Lean => {
            if binding.selector().is_some() {
                return Err("Lean binding carries a Kani selector".into());
            }
            match binding.driver() {
                Some(crate::LeanDriver::Direct) => {
                    (1, "Lean Direct requires exactly one checked input")
                }
                Some(crate::LeanDriver::LakeEnv) => (
                    3,
                    "LakeEnv requires module, lakefile and lean-toolchain inputs in order",
                ),
                Some(crate::LeanDriver::LakeBuild) => {
                    return Err("LakeBuild is not a bindable Lean driver".into());
                }
                None => return Err("Lean binding is missing its driver".into()),
            }
        }
    };
    if plan.input_files.len() != expected_inputs {
        return Err(cardinality_reason.into());
    }
    Ok(())
}

#[cfg(feature = "std")]
fn is_genuine_lake_executable_role(arg: &str) -> bool {
    crate::command::validate_executable_string(arg, "Lean").is_ok()
}

#[cfg(feature = "std")]
fn structural_binding_check(
    plan: &InvocationPlan,
    binding: &crate::PlanBinding,
) -> Result<(), String> {
    if plan.input_files.len() != binding.input_digests().len() {
        return Err(format!(
            "input set differs from the binding: {} files, {} digests",
            plan.input_files.len(),
            binding.input_digests().len()
        ));
    }
    if plan.input_files.is_empty() {
        return Err("the input is not the last argument".into());
    }
    let lake_env =
        plan.kind == CommandKind::Lean && binding.driver() == Some(crate::LeanDriver::LakeEnv);
    let input = &plan.input_files[0];
    let working_directory = plan.working_directory.as_deref();
    if plan
        .args
        .last()
        .is_none_or(|arg| !argument_names_input(arg, input, working_directory))
    {
        return Err("the input is not the last argument".into());
    }
    let last_index = plan.args.len() - 1;
    for (index, arg) in plan.args.iter().enumerate() {
        if index == last_index {
            continue;
        }
        if argument_names_input(arg, input, working_directory) {
            return Err(format!(
                "ambiguous input: argument {index} also names the checked input"
            ));
        }
    }
    let skip_role = |index: usize| -> bool {
        if plan.kind == CommandKind::Lean {
            if lake_env {
                let arg = &plan.args[index];
                if index == 0 && arg == "env" {
                    return true;
                }
                if index == 1 && is_genuine_lake_executable_role(arg) {
                    return true;
                }
                return false;
            }
            return false;
        }
        match plan.kind {
            CommandKind::Smt => index == 0 && plan.args.first().is_some_and(|arg| arg == "-smt2"),
            CommandKind::Kani => {
                let harness_flag = plan.args.first().is_some_and(|arg| arg == "--harness");
                harness_flag && (index == 0 || index == 1)
            }
            CommandKind::Lean => false,
        }
    };
    for (index, arg) in plan.args.iter().enumerate() {
        if index == last_index || skip_role(index) {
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
        return Err(format!(
            "unexpected file argument {index}: {}",
            path.display()
        ));
    }
    Ok(())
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
    discarded: Arc<AtomicBool>,
    read_error: Arc<Mutex<Option<String>>>,
    finished: Arc<(Mutex<bool>, Condvar)>,
}

#[cfg(feature = "std")]
impl StreamCapture {
    fn spawn(mut reader: impl Read + Send + 'static) -> Self {
        let capture = Self {
            bytes: Arc::new(Mutex::new(Vec::new())),
            discarded: Arc::new(AtomicBool::new(false)),
            read_error: Arc::new(Mutex::new(None)),
            finished: Arc::new((Mutex::new(false), Condvar::new())),
        };
        let bytes = Arc::clone(&capture.bytes);
        let discarded = Arc::clone(&capture.discarded);
        let read_error = Arc::clone(&capture.read_error);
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
                            discarded.store(true, Ordering::Relaxed);
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        *read_error.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(error.to_string());
                        break;
                    }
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
        self.discarded.load(Ordering::Relaxed)
    }

    fn read_error(&self) -> Option<String> {
        self.read_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn incomplete(&self) -> bool {
        self.truncated() || self.read_error().is_some()
    }
}

#[cfg(feature = "std")]
fn format_deadline(duration: Duration) -> String {
    let seconds = duration.as_secs();
    let nanos = duration.subsec_nanos();
    if nanos == 0 {
        format!("{seconds}s")
    } else if seconds == 0 && nanos.is_multiple_of(1_000_000) {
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
fn seal_observed(fields: ExecutionResultFields, authority: ExecutionAuthority) -> ExecutionResult {
    // SAFETY: every caller is inside `LocalProcessRunner` and populates every
    // field from the run's actual observation and decision. `CheckingInvocation`
    // is passed only after the original bound plan was retained, the role
    // grammar and staged argument production were validated, the retained bytes
    // were staged, capture was complete and non-expired, and the outcome was a
    // genuine checking (non-DryRun, non-Failure) outcome.
    unsafe { ExecutionResult::from_observed_fields(fields, authority) }
}

#[cfg(feature = "std")]
struct DeadlineFailureData {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    output_truncated: bool,
    backend_version: Option<String>,
    artifact_digest_at_execution: Option<String>,
    exit_code: Option<i32>,
}

#[cfg(feature = "std")]
fn deadline_failure(
    plan: &InvocationPlan,
    per_process: Duration,
    data: DeadlineFailureData,
) -> ExecutionResult {
    let DeadlineFailureData {
        stdout,
        stderr,
        output_truncated,
        backend_version,
        artifact_digest_at_execution,
        exit_code,
    } = data;
    let stdout = String::from_utf8_lossy(&stdout).into_owned();
    let mut stderr = String::from_utf8_lossy(&stderr).into_owned();
    if !stderr.is_empty() && !stderr.ends_with('\n') {
        stderr.push('\n');
    }
    stderr.push_str(&deadline_text(per_process));
    seal_observed(
        ExecutionResultFields {
            plan: plan.clone(),
            status: ExecutionStatus::Failure,
            stdout,
            stderr,
            exit_code,
            backend_version,
            smt_output: None,
            lean_output: None,
            artifact_digest_at_execution,
            output_truncated,
        },
        ExecutionAuthority::ObservedOnly,
    )
}

/// Local process runner. A deadline bounds the whole execution: the version
/// probe, the spawn, the wait and output collection all draw on one budget.
/// Output is drained concurrently into bounded buffers; a stream past the cap
/// is reported via `output_truncated` rather than cut silently. If the deadline
/// expires while a grandchild still holds a pipe write end, the reader threads
/// are detached and finish when the last write end closes; the result does not
/// wait for them.
///
/// A bound plan is validated against the admitted per-backend invocation
/// production before any probe or spawn. Its checked inputs are hashed once in
/// order and retained in memory; staging never reopens the source paths. Bound
/// plans probe in an owned empty probe directory, create an owned check tree
/// (or absolute snapshot) only afterward, and clean every owned path on every
/// exit.
///
/// Trust limitation: the configured prover executable is trusted to implement
/// the admitted CLI semantics. This grammar proves argument roles and staged
/// bytes, not that an arbitrary executable actually reads or checks its input.
///
/// Input acquisition checks that the checked path is a regular file before
/// reading it; the read itself is not time-bounded (a regular file on a hung
/// filesystem is outside the runner's deadline).
#[cfg(feature = "std")]
impl LocalProcessRunner {
    fn run_with_hooks(&self, plan: &InvocationPlan, hooks: &mut RunHooks) -> ExecutionResult {
        let started = Instant::now();
        let mut artifact_digest_at_execution = None;
        let mut execution_args = plan.args.clone();
        let mut main_cwd = plan.working_directory.clone();
        let backend_version: Option<String>;
        let mut _check_root_guard: Option<OwnedDirGuard> = None;
        let mut file_guards: Vec<OwnedFileGuard> = Vec::new();
        let mut bound_invariant_ready = false;
        let fail = |stderr: String, digest: Option<String>| {
            seal_observed(
                ExecutionResultFields {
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
                },
                ExecutionAuthority::ObservedOnly,
            )
        };
        let Some(deadline_at) = started.checked_add(self.per_process) else {
            return fail("deadline out of range".into(), None);
        };
        if let Some(hook) = hooks.on_original_deadline.as_mut() {
            hook(deadline_at);
        }

        if let Some(binding) = &plan.binding {
            if let Err(reason) = precheck_bound_invocation_shape(plan, binding) {
                return fail(format!("unsupported invocation: {reason}"), None);
            }
            if let Err(message) = structural_binding_check(plan, binding) {
                return fail(message, None);
            }
            let shape = match validate_original_invocation(plan, binding) {
                Ok(shape) => shape,
                Err(reason) => {
                    return fail(format!("unsupported invocation: {reason}"), None);
                }
            };
            let mut retained = Vec::with_capacity(plan.input_files.len());
            for (index, path) in plan.input_files.iter().enumerate() {
                if index == 0 {
                    let metadata = match fs::metadata(path) {
                        Ok(metadata) => metadata,
                        Err(_) => return fail(format!("artifact missing: {path}"), None),
                    };
                    if !metadata.is_file() {
                        return fail(format!("input is not a regular file: {path}"), None);
                    }
                    let bytes = match fs::read(path) {
                        Ok(bytes) => bytes,
                        Err(_) => return fail(format!("artifact missing: {path}"), None),
                    };
                    let digest = sha256_hex(&bytes);
                    artifact_digest_at_execution = Some(digest.clone());
                    let expected = &binding.input_digests()[0];
                    if digest.as_str() != expected.as_str() {
                        return fail(
                            format!("artifact changed after export: {expected} != {digest}"),
                            artifact_digest_at_execution,
                        );
                    }
                    retained.push(bytes);
                } else {
                    let expected = &binding.input_digests()[index];
                    let bytes = match fs::metadata(path) {
                        Ok(metadata) if metadata.is_file() => match fs::read(path) {
                            Ok(bytes) => bytes,
                            Err(_) => {
                                return fail(
                                    format!("project input changed after export: {path}"),
                                    artifact_digest_at_execution,
                                );
                            }
                        },
                        _ => {
                            return fail(
                                format!("project input changed after export: {path}"),
                                artifact_digest_at_execution,
                            );
                        }
                    };
                    if sha256_hex(&bytes) != *expected {
                        return fail(
                            format!("project input changed after export: {path}"),
                            artifact_digest_at_execution,
                        );
                    }
                    retained.push(bytes);
                }
            }
            let temp_base = match hooks
                .temp_directory
                .clone()
                .map_or_else(resolved_temp_directory, Ok)
            {
                Ok(path) => path,
                Err(error) => {
                    return fail(error, artifact_digest_at_execution);
                }
            };
            if let Err(message) = ensure_representable_temp(&temp_base) {
                return fail(message, artifact_digest_at_execution);
            }
            let digest_prefix = artifact_digest_at_execution
                .as_deref()
                .unwrap_or("0000000000000000")
                .to_string();
            let (probe_path, probe_guard) = match create_owned_directory_in(
                &temp_base,
                "probe",
                &digest_prefix,
                hooks.forced_stem.as_deref(),
                hooks.fail_probe_root,
            ) {
                Ok(value) => value,
                Err(error) => return fail(error, artifact_digest_at_execution),
            };
            let probe_dir = probe_path.to_str().map(str::to_string).unwrap_or_default();
            if let Some(hook) = hooks.before_probe.as_mut() {
                hook();
            }
            backend_version =
                probe_backend_version(&plan.executable, Some(&probe_dir), deadline_at, hooks);
            drop(probe_guard);
            if Instant::now() >= deadline_at {
                return deadline_failure(
                    plan,
                    self.per_process,
                    DeadlineFailureData {
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        output_truncated: false,
                        backend_version,
                        artifact_digest_at_execution,
                        exit_code: None,
                    },
                );
            }
            match &shape {
                BoundShape::Smt { .. } | BoundShape::Kani { .. } | BoundShape::LeanDirect => {
                    let digest = artifact_digest_at_execution.clone().unwrap_or_default();
                    let (snapshot_path, snapshot_file_guard) = match create_snapshot_file_in(
                        &temp_base,
                        &retained[0],
                        &digest,
                        &plan.input_files[0],
                        hooks,
                    ) {
                        Ok(value) => value,
                        Err(error) => return fail(error, artifact_digest_at_execution),
                    };
                    let Some(snapshot_string) = snapshot_path.to_str().map(str::to_string) else {
                        drop(snapshot_file_guard);
                        return fail(
                            "snapshot path is not valid UTF-8".into(),
                            artifact_digest_at_execution,
                        );
                    };
                    file_guards.push(snapshot_file_guard);
                    let last = execution_args.len() - 1;
                    execution_args[last] = snapshot_string.clone();
                    if let Some(hook) = hooks.after_substitution.as_mut() {
                        hook(&mut execution_args);
                    }
                    if let Err(reason) = validate_execution_arguments(
                        &shape,
                        &execution_args,
                        Some(&snapshot_string),
                        None,
                        None,
                    ) {
                        return fail(
                            format!("unsupported invocation: {reason}"),
                            artifact_digest_at_execution,
                        );
                    }
                }
                BoundShape::LakeEnv {
                    relative_module, ..
                } => {
                    let (check_root, root_guard) = match create_owned_directory_in(
                        &temp_base,
                        "check",
                        &digest_prefix,
                        hooks.forced_stem.as_deref(),
                        hooks.fail_stage_root,
                    ) {
                        Ok(value) => value,
                        Err(error) => return fail(error, artifact_digest_at_execution),
                    };
                    let Some(root_string) = check_root.to_str().map(str::to_string) else {
                        drop(root_guard);
                        return fail(
                            "snapshot path is not valid UTF-8".into(),
                            artifact_digest_at_execution,
                        );
                    };
                    let staged_module = check_root.join(Path::new(relative_module));
                    let module_guard = match write_staged_file(&staged_module, &retained[0], hooks)
                    {
                        Ok(guard) => guard,
                        Err(error) => {
                            drop(root_guard);
                            return fail(error, artifact_digest_at_execution);
                        }
                    };
                    file_guards.push(module_guard);
                    let lakefile_path = check_root.join("lakefile.lean");
                    let lakefile_guard =
                        match write_staged_file(&lakefile_path, &retained[1], hooks) {
                            Ok(guard) => guard,
                            Err(error) => {
                                drop(root_guard);
                                return fail(error, artifact_digest_at_execution);
                            }
                        };
                    file_guards.push(lakefile_guard);
                    let toolchain_path = check_root.join("lean-toolchain");
                    let toolchain_guard =
                        match write_staged_file(&toolchain_path, &retained[2], hooks) {
                            Ok(guard) => guard,
                            Err(error) => {
                                drop(root_guard);
                                return fail(error, artifact_digest_at_execution);
                            }
                        };
                    file_guards.push(toolchain_guard);
                    if let Some(hook) = hooks.after_substitution.as_mut() {
                        hook(&mut execution_args);
                    }
                    if let Err(reason) = validate_execution_arguments(
                        &shape,
                        &execution_args,
                        None,
                        Some(&check_root),
                        Some(&staged_module),
                    ) {
                        drop(root_guard);
                        return fail(
                            format!("unsupported invocation: {reason}"),
                            artifact_digest_at_execution,
                        );
                    }
                    main_cwd = Some(root_string);
                    _check_root_guard = Some(root_guard);
                }
            }
            bound_invariant_ready = true;
            if Instant::now() >= deadline_at {
                return deadline_failure(
                    plan,
                    self.per_process,
                    DeadlineFailureData {
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        output_truncated: false,
                        backend_version,
                        artifact_digest_at_execution,
                        exit_code: None,
                    },
                );
            }
        } else {
            if let Err(error) =
                crate::command::validate_executable_string(&plan.executable, "executable")
            {
                return fail(
                    format!("unsupported invocation: {}", invocation_error_reason(error)),
                    None,
                );
            }
            if let Some(input) = plan.input_files.first() {
                let metadata = match fs::metadata(input) {
                    Ok(metadata) => metadata,
                    Err(_) => return fail(format!("artifact missing: {input}"), None),
                };
                if !metadata.is_file() {
                    return fail(format!("input is not a regular file: {input}"), None);
                }
                let bytes = match fs::read(input) {
                    Ok(bytes) => bytes,
                    Err(_) => return fail(format!("artifact missing: {input}"), None),
                };
                let digest = sha256_hex(&bytes);
                artifact_digest_at_execution = Some(digest.clone());
                let temp_base = match hooks
                    .temp_directory
                    .clone()
                    .map_or_else(resolved_temp_directory, Ok)
                {
                    Ok(path) => path,
                    Err(error) => return fail(error, artifact_digest_at_execution),
                };
                if let Err(message) = ensure_representable_temp(&temp_base) {
                    return fail(message, artifact_digest_at_execution);
                }
                let (snapshot_path, snapshot_file_guard) =
                    match create_snapshot_file_in(&temp_base, &bytes, &digest, input, hooks) {
                        Ok(value) => value,
                        Err(error) => return fail(error, artifact_digest_at_execution),
                    };
                let Some(snapshot_string) = snapshot_path.to_str().map(str::to_string) else {
                    drop(snapshot_file_guard);
                    return fail(
                        "snapshot path is not valid UTF-8".into(),
                        artifact_digest_at_execution,
                    );
                };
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
                file_guards.push(snapshot_file_guard);
            }
            if let Some(hook) = hooks.before_probe.as_mut() {
                hook();
            }
            backend_version = probe_backend_version(
                &plan.executable,
                plan.working_directory.as_deref(),
                deadline_at,
                hooks,
            );
            if Instant::now() >= deadline_at {
                return deadline_failure(
                    plan,
                    self.per_process,
                    DeadlineFailureData {
                        stdout: Vec::new(),
                        stderr: Vec::new(),
                        output_truncated: false,
                        backend_version,
                        artifact_digest_at_execution,
                        exit_code: None,
                    },
                );
            }
        }

        let mut command = Command::new(&plan.executable);
        command.args(&execution_args);
        if let Some(dir) = &main_cwd {
            command.current_dir(dir);
        }
        command.stdout(Stdio::piped()).stderr(Stdio::piped());

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(err) => {
                return seal_observed(
                    ExecutionResultFields {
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
                    },
                    ExecutionAuthority::ObservedOnly,
                );
            }
        };

        let stdout_capture = match hooks.stdout_capture_override.take() {
            Some(reader) => StreamCapture::spawn(reader),
            None => StreamCapture::spawn(
                child
                    .stdout
                    .take()
                    .expect("piped stdout handle should be present"),
            ),
        };
        let stderr_capture = match hooks.stderr_capture_override.take() {
            Some(reader) => StreamCapture::spawn(reader),
            None => StreamCapture::spawn(
                child
                    .stderr
                    .take()
                    .expect("piped stderr handle should be present"),
            ),
        };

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
                            DeadlineFailureData {
                                stdout,
                                stderr,
                                output_truncated: truncated,
                                backend_version,
                                artifact_digest_at_execution,
                                exit_code: None,
                            },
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
                            DeadlineFailureData {
                                stdout,
                                stderr,
                                output_truncated: truncated,
                                backend_version,
                                artifact_digest_at_execution,
                                exit_code: None,
                            },
                        );
                    }
                    std::thread::sleep(remaining.min(Duration::from_millis(100)));
                }
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return seal_observed(
                        ExecutionResultFields {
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
                        },
                        ExecutionAuthority::ObservedOnly,
                    );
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
                DeadlineFailureData {
                    stdout,
                    stderr,
                    output_truncated: truncated,
                    backend_version,
                    artifact_digest_at_execution,
                    exit_code: None,
                },
            );
        }

        let stdout_bytes = stdout_capture.bytes();
        let stderr_bytes = stderr_capture.bytes();
        let output_truncated = stdout_capture.truncated() || stderr_capture.truncated();
        let stdout_read_error = stdout_capture.read_error();
        let stderr_read_error = stderr_capture.read_error();
        let capture_incomplete = stdout_capture.incomplete() || stderr_capture.incomplete();
        let stdout = String::from_utf8_lossy(&stdout_bytes).into_owned();
        let mut stderr = String::from_utf8_lossy(&stderr_bytes).into_owned();
        if let Some(error) = &stdout_read_error {
            if !stderr.is_empty() && !stderr.ends_with('\n') {
                stderr.push('\n');
            }
            stderr.push_str(&format!("stdout read error: {error}\n"));
        }
        if let Some(error) = &stderr_read_error {
            if !stderr.is_empty() && !stderr.ends_with('\n') {
                stderr.push('\n');
            }
            stderr.push_str(&format!("stderr read error: {error}\n"));
        }
        let process_success = exit_status.success();
        let exit_code = exit_status.code();
        let capture_untrusted = capture_incomplete || output_truncated;
        let mut status = classify_status(plan.kind, process_success, &stdout, &stderr);
        if capture_untrusted {
            status = ExecutionStatus::Failure;
        }
        let mut kani_augmented = false;
        if plan.kind == CommandKind::Kani && !kani_has_completion_record(&stdout, &stderr) {
            if !stderr.is_empty() && !stderr.ends_with('\n') {
                stderr.push('\n');
            }
            stderr.push_str("kani: no completion record");
            kani_augmented = true;
            status = classify_status(plan.kind, process_success, &stdout, &stderr);
            if capture_untrusted {
                status = ExecutionStatus::Failure;
            }
        }
        if let Some(hook) = hooks.after_classification.as_mut()
            && let Some(forced) = hook(deadline_at)
        {
            hooks.forced_final_now = Some(forced);
        }
        let smt_output = match plan.kind {
            CommandKind::Smt => Some(parse_smt_output(&stdout, &stderr)),
            CommandKind::Lean | CommandKind::Kani => None,
        };
        let lean_output = match plan.kind {
            CommandKind::Lean => Some(parse_lean_output(&stdout, &stderr)),
            CommandKind::Smt | CommandKind::Kani => None,
        };
        if let Some(hook) = hooks.after_cache.as_mut()
            && let Some(forced) = hook(deadline_at)
        {
            hooks.forced_final_now = Some(forced);
        }
        let expired = match hooks.forced_final_now {
            Some(now) => now >= deadline_at,
            None => Instant::now() >= deadline_at,
        };
        if expired {
            let expiry_stderr = if kani_augmented {
                stderr.into_bytes()
            } else {
                stderr_bytes
            };
            return deadline_failure(
                plan,
                self.per_process,
                DeadlineFailureData {
                    stdout: stdout_bytes,
                    stderr: expiry_stderr,
                    output_truncated,
                    backend_version,
                    artifact_digest_at_execution,
                    exit_code,
                },
            );
        }
        let authority = if bound_invariant_ready
            && !output_truncated
            && !capture_incomplete
            && !matches!(status, ExecutionStatus::Failure | ExecutionStatus::DryRun)
        {
            ExecutionAuthority::CheckingInvocation
        } else {
            ExecutionAuthority::ObservedOnly
        };
        seal_observed(
            ExecutionResultFields {
                plan: plan.clone(),
                status,
                stdout,
                stderr,
                exit_code,
                backend_version,
                smt_output,
                lean_output,
                artifact_digest_at_execution,
                output_truncated,
            },
            authority,
        )
    }
}

#[cfg(feature = "std")]
impl VerifierRunner for LocalProcessRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        let mut hooks = RunHooks::default();
        self.run_with_hooks(plan, &mut hooks)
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

    let lines = physical_lines(stdout);
    let mut index = 0;
    while index < lines.len() {
        let content = physical_line_content(lines[index]);
        let trimmed = content.trim();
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
                    model_lines.extend(
                        block
                            .iter()
                            .map(|raw| physical_line_content(raw).trim().to_string()),
                    );
                } else {
                    non_response_lines.extend(
                        block
                            .iter()
                            .map(|raw| physical_line_content(raw).trim().to_string()),
                    );
                }
            } else {
                let value = if allowed && block.len() == 1 {
                    smt_reason_value_line(physical_line_content(block[0]))
                } else {
                    None
                };
                if allowed && let Some(value) = value {
                    seen_block = true;
                    reason_unknown = Some(value);
                } else {
                    non_response_lines.extend(
                        block
                            .iter()
                            .map(|raw| physical_line_content(raw).trim().to_string()),
                    );
                    reason_unknown = None;
                }
            }
            continue;
        }
        non_response_lines.push(trimmed.to_string());
        index += 1;
    }

    let stderr_lines = physical_lines(stderr);
    for raw in &stderr_lines {
        let trimmed = physical_line_content(raw).trim();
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
        let first_line = stderr_lines
            .first()
            .map(|raw| physical_line_content(raw))
            .unwrap_or_default();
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

struct PhysicalLineIter<'a> {
    input: &'a str,
    start: usize,
}

impl<'a> PhysicalLineIter<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, start: 0 }
    }
}

impl<'a> Iterator for PhysicalLineIter<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        let bytes = self.input.as_bytes();
        if self.start >= bytes.len() {
            return None;
        }
        if let Some(relative) = bytes[self.start..].iter().position(|&byte| byte == b'\n') {
            let end = self.start + relative + 1;
            let line = &self.input[self.start..end];
            self.start = end;
            Some(line)
        } else {
            let line = &self.input[self.start..];
            self.start = bytes.len();
            Some(line)
        }
    }
}

/// Split `input` into physical lines preserving each line's raw content and
/// terminator. A line ends at LF; a CR immediately before that LF belongs to
/// the CRLF terminator. A standalone CR remains inside the line content.
fn physical_lines(input: &str) -> Vec<&str> {
    PhysicalLineIter::new(input).collect()
}

fn physical_line_content(raw: &str) -> &str {
    if let Some(content) = raw.strip_suffix("\r\n") {
        content
    } else if let Some(content) = raw.strip_suffix('\n') {
        content
    } else {
        raw
    }
}

fn smt_reason_value_line(line: &str) -> Option<String> {
    // Raw check before any trim: a reason block is one physical line with no
    // CR or LF inside its raw value.
    if line.contains('\n') || line.contains('\r') {
        return None;
    }
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("(:reason-unknown")?;
    if !rest
        .chars()
        .next()
        .is_some_and(|ch| ch.is_whitespace() || ch == ')')
    {
        return None;
    }
    let rest = rest.trim_end();
    let raw_inner = rest.strip_suffix(')')?;
    if raw_inner.contains('\n')
        || raw_inner.contains('\r')
        || raw_inner.contains('(')
        || raw_inner.contains(')')
    {
        return None;
    }
    let inner = raw_inner.trim();
    if inner.is_empty() {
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
/// Returns `(valid, raw_physical_lines, next_index)`. The block is valid only
/// when its parentheses balance to zero and the closing line has no trailing
/// text. Raw line content and terminators are preserved.
fn take_balanced_block<'a>(lines: &'a [&'a str], start: usize) -> (bool, Vec<&'a str>, usize) {
    let mut block = Vec::new();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    let mut started = false;
    for (offset, raw) in lines[start..].iter().enumerate() {
        let content = physical_line_content(raw);
        block.push(*raw);
        for (byte_index, ch) in content.char_indices() {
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
                        let rest = &content[byte_index + ch.len_utf8()..];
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

/// Accepted source identity for physical-line Lean diagnostic attribution.
///
/// Direct module paths are matched by Lean file identity. Snapshot aliases
/// must carry a filename token that is a prefix of the actual execution
/// artifact digest or the bound input digest; a bare `snapshot-*` name fails
/// closed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DiagnosticSource<'a> {
    module_name: Option<&'a str>,
    execution_digest: Option<&'a str>,
    bound_digest: Option<&'a str>,
}

impl<'a> DiagnosticSource<'a> {
    pub(crate) fn from_result(
        module_name: Option<&'a str>,
        result: Option<&'a ExecutionResult>,
    ) -> Self {
        let execution_digest =
            result.and_then(|result| result.artifact_digest_at_execution.as_deref());
        let bound_digest = result.and_then(|result| {
            result
                .plan
                .binding
                .as_ref()
                .and_then(|binding| binding.input_digests().first())
                .map(String::as_str)
        });
        Self {
            module_name,
            execution_digest,
            bound_digest,
        }
    }

    pub(crate) fn from_digests(
        module_name: Option<&'a str>,
        execution_digest: Option<&'a str>,
        bound_digest: Option<&'a str>,
    ) -> Self {
        Self {
            module_name,
            execution_digest,
            bound_digest,
        }
    }

    pub(crate) fn module(module_name: &'a str) -> Self {
        Self {
            module_name: Some(module_name),
            execution_digest: None,
            bound_digest: None,
        }
    }

    pub(crate) fn legacy() -> Self {
        Self {
            module_name: None,
            execution_digest: None,
            bound_digest: None,
        }
    }

    fn accepts(self, file: Option<&str>) -> bool {
        let Some(file) = file else {
            return false;
        };
        let file = strip_diagnostic_brackets(file);
        if is_directory_shaped_path(file) {
            return false;
        }
        if self.module_name.is_none()
            && self.execution_digest.is_none()
            && self.bound_digest.is_none()
        {
            // Legacy context-free helpers cannot establish source identity;
            // physical-line-only attribution therefore fails closed.
            return false;
        }
        if direct_lean_module_file_matches(file, self.module_name) {
            return true;
        }
        snapshot_alias_matches(file, self.execution_digest, self.bound_digest)
    }
}

fn strip_diagnostic_brackets(file: &str) -> &str {
    file.strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(file)
}

fn is_directory_shaped_path(file: &str) -> bool {
    file.is_empty()
        || file.ends_with('/')
        || file
            .rsplit('/')
            .next()
            .is_some_and(|segment| segment == "." || segment == "..")
}

fn direct_lean_module_file_matches(file: &str, module_name: Option<&str>) -> bool {
    let Some(module_name) = module_name else {
        return false;
    };
    let path = Path::new(file);
    if path.extension().and_then(|extension| extension.to_str()) != Some("lean") {
        return false;
    }
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return false;
    };
    stem == module_name
}

fn split_numeric_snapshot_component(value: &str) -> Option<&str> {
    let (component, rest) = value.split_once('-')?;
    if component.is_empty() || !component.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    Some(rest)
}

fn snapshot_alias_digest_prefix(stem: &str) -> Option<&str> {
    let rest = if let Some(rest) = stem.strip_prefix("snapshot-") {
        rest
    } else {
        let rest = stem.strip_prefix("karpal-verify-snapshot-")?;
        let rest = split_numeric_snapshot_component(rest)?;
        let rest = split_numeric_snapshot_component(rest)?;
        split_numeric_snapshot_component(rest)?
    };
    let (hex, nonce) = match rest.split_once('-') {
        Some((hex, nonce)) => (hex, Some(nonce)),
        None => (rest, None),
    };
    if let Some(nonce) = nonce
        && (nonce.is_empty() || !nonce.chars().all(|ch| ch.is_ascii_digit()))
    {
        return None;
    }
    if hex.len() < 8 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    Some(hex)
}

fn snapshot_alias_matches(
    file: &str,
    execution_digest: Option<&str>,
    bound_digest: Option<&str>,
) -> bool {
    let path = Path::new(file);
    if path.extension().and_then(|extension| extension.to_str()) != Some("lean") {
        return false;
    }
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return false;
    };
    let Some(prefix) = snapshot_alias_digest_prefix(stem) else {
        return false;
    };
    let digest_matches = |digest: &str| {
        digest
            .to_ascii_lowercase()
            .starts_with(&prefix.to_ascii_lowercase())
    };
    execution_digest.is_some_and(digest_matches) || bound_digest.is_some_and(digest_matches)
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

    /// Number of lines that were JSON candidates (or rejected root-array
    /// candidates) but were not one complete top-level diagnostic record.
    pub fn malformed_count(&self) -> usize {
        self.malformed_lines.len()
    }

    /// Context-free legacy theorem attribution using explicit theorem hits and
    /// unqualified names. Physical-line-only attribution is refused because a
    /// context-free helper cannot establish source identity; this behavior is
    /// recorded for U40. Use [`Self::theorem_diagnostics_in_module`] for
    /// qualified witnesses and module source identity.
    pub fn theorem_diagnostics<'a>(&'a self, theorem: &LeanTheorem) -> Vec<&'a LeanDiagnostic> {
        self.theorem_diagnostics_for_source(DiagnosticSource::legacy(), theorem)
    }

    pub(crate) fn theorem_diagnostics_for_source<'a>(
        &'a self,
        source: DiagnosticSource<'_>,
        theorem: &LeanTheorem,
    ) -> Vec<&'a LeanDiagnostic> {
        self.diagnostics
            .iter()
            .filter(|diagnostic| {
                diagnostic_matches_theorem(diagnostic, source.module_name, theorem, source)
            })
            .collect()
    }

    /// Module-aware diagnostic attribution seam: resolves unqualified names
    /// relative to `module_name` and qualified `«M».«name»` / `M.name`
    /// references against the normalized `LeanTheorem::witness_ref(module_name)`.
    pub fn theorem_diagnostics_in_module<'a>(
        &'a self,
        module_name: &str,
        theorem: &LeanTheorem,
    ) -> Vec<&'a LeanDiagnostic> {
        self.theorem_diagnostics_for_source(DiagnosticSource::module(module_name), theorem)
    }

    /// Context-free legacy failure attribution using explicit theorem hits and
    /// unqualified names. Physical-line-only attribution fails closed without
    /// source identity (recorded for U40); see
    /// [`Self::has_theorem_failure_in_module`] for module-aware consumption.
    pub fn has_theorem_failure(&self, theorem: &LeanTheorem) -> bool {
        self.has_theorem_failure_for_source(DiagnosticSource::legacy(), theorem)
    }

    pub(crate) fn has_theorem_failure_for_source(
        &self,
        source: DiagnosticSource<'_>,
        theorem: &LeanTheorem,
    ) -> bool {
        self.aggregate_hit_matches_theorem(source.module_name, theorem)
            || self.diagnostics.iter().any(|diagnostic| {
                diagnostic_matches_theorem(diagnostic, source.module_name, theorem, source)
            })
    }

    /// Module-aware theorem-failure attribution seam over all parser-level
    /// hits and diagnostics.
    pub fn has_theorem_failure_in_module(&self, module_name: &str, theorem: &LeanTheorem) -> bool {
        self.has_theorem_failure_for_source(DiagnosticSource::module(module_name), theorem)
    }

    fn aggregate_hit_matches_theorem(
        &self,
        module_name: Option<&str>,
        theorem: &LeanTheorem,
    ) -> bool {
        if self
            .standalone_theorem_hits
            .iter()
            .any(|hit| lean_hit_matches_theorem(hit, module_name, theorem))
        {
            return true;
        }
        self.theorem_hits.iter().any(|hit| {
            lean_hit_matches_theorem(hit, module_name, theorem)
                && !self
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.theorem_hits.iter().any(|dh| dh == hit))
        })
    }
}

fn normalize_metadata_component(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix('«')
        .and_then(|rest| rest.strip_suffix('»'))
    {
        inner.to_string()
    } else {
        trimmed.to_string()
    }
}

fn lean_hit_matches_theorem(hit: &str, module_name: Option<&str>, theorem: &LeanTheorem) -> bool {
    let Some(components) = parse_lean_reference_components(hit) else {
        return false;
    };
    if components.len() == 1 {
        components[0] == normalize_metadata_component(&theorem.theorem_name)
    } else {
        let Some(module_name) = module_name else {
            return false;
        };
        let witness = theorem.witness_ref(module_name);
        parse_lean_reference_components(&witness).is_some_and(|w| w == components)
    }
}

fn diagnostic_matches_theorem(
    diagnostic: &LeanDiagnostic,
    module_name: Option<&str>,
    theorem: &LeanTheorem,
    source: DiagnosticSource<'_>,
) -> bool {
    if let Some(line) = diagnostic.line
        && !theorem.contains_line(line)
    {
        return false;
    }
    if !diagnostic.theorem_hits.is_empty() {
        return diagnostic
            .theorem_hits
            .iter()
            .any(|hit| lean_hit_matches_theorem(hit, module_name, theorem));
    }
    diagnostic
        .line
        .is_some_and(|line| theorem.contains_line(line))
        && diagnostic.column.is_some()
        && source.accepts(diagnostic.file.as_deref())
}

#[cfg(test)]
std::thread_local! {
    static LEAN_READER_DECODE_CALLS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// Shared strict decode seam for runner-level JSON candidates, including
/// nonmatching `[` candidates routed through the original-line decoder.
fn decode_lean_reader_json(
    line: &str,
) -> Result<(String, String, JsonTranscriptPolicy), JsonRecordError> {
    #[cfg(test)]
    LEAN_READER_DECODE_CALLS.with(|calls| calls.set(calls.get() + 1));
    let (values, policy) =
        decode_top_level_string_fields_with_policy(line, &["severity", "message"])?;
    let mut values = values.into_iter();
    match (values.next().flatten(), values.next().flatten()) {
        (Some(severity), Some(message))
            if matches!(severity.as_str(), "info" | "warning" | "error") =>
        {
            Ok((severity, message, policy))
        }
        _ => Err(JsonRecordError::NotDiagnostic),
    }
}

fn record_json_lean_diagnostic(
    severity: String,
    message: String,
    policy: JsonTranscriptPolicy,
    diagnostics: &mut Vec<LeanDiagnostic>,
    theorem_hits: &mut BTreeSet<String>,
    sorry_count: &mut usize,
) {
    if policy.admission {
        *sorry_count += 1;
    }
    let hits = extract_theorem_hits(&message);
    theorem_hits.extend(hits.iter().cloned());
    let diagnostic_is_error = severity == "error";
    let synthetic = (policy.error_marker && !diagnostic_is_error).then(|| LeanDiagnostic {
        file: None,
        line: None,
        column: None,
        severity: "error".into(),
        message: message.clone(),
        theorem_hits: hits.clone(),
    });
    diagnostics.push(LeanDiagnostic {
        file: None,
        line: None,
        column: None,
        severity,
        message,
        theorem_hits: hits,
    });
    if let Some(synthetic) = synthetic {
        diagnostics.push(synthetic);
    }
}

/// Parse Lean stdout/stderr into structured diagnostics and theorem references.
/// Transcript-wide rules are applied to every line of both streams: any line
/// containing `sorry` is an admission, and any line with an error marker counts
/// as an error even when it does not parse into a diagnostic.
///
/// Original physical lines are framed without Unicode trimming for candidate
/// detection. A line whose first Unicode-non-whitespace character is `{` or
/// U+FEFF is a strict JSON candidate: the whole original line must decode as
/// one complete top-level diagnostic record under the strict bounded JSON
/// grammar, or it is malformed and counts as an error. A line whose first
/// non-whitespace character is `[` is first tested against the anchored
/// bracket-location grammar `^\[[^\]"]+\]:[0-9]+:[0-9]+: (info|warning|error): `;
/// if that does not match it is a strict JSON candidate, which rejects root
/// arrays without a permissive plain-text fallback. All other lines use the
/// ordinary plain-text diagnostic grammar.
pub fn parse_lean_output(stdout: &str, stderr: &str) -> LeanOutput {
    let mut diagnostics = Vec::new();
    let mut theorem_hits = BTreeSet::new();
    let mut standalone_theorem_hits = BTreeSet::new();
    let mut sorry_count = 0usize;
    let mut malformed_lines = Vec::new();

    let all_lines = PhysicalLineIter::new(stdout).chain(PhysicalLineIter::new(stderr));

    for raw in all_lines {
        let line = physical_line_content(raw);
        let Some(first) = line.chars().find(|ch| !ch.is_whitespace()) else {
            continue;
        };
        if first == '{' || first == '\u{feff}' {
            match decode_lean_reader_json(line) {
                Ok((severity, message, policy)) => record_json_lean_diagnostic(
                    severity,
                    message,
                    policy,
                    &mut diagnostics,
                    &mut theorem_hits,
                    &mut sorry_count,
                ),
                Err(_) => malformed_lines.push(line.to_string()),
            }
            continue;
        }
        if first == '[' {
            if let Some(parsed) = parse_bracket_diagnostic_line(line) {
                let lower = line.to_ascii_lowercase();
                if lower.contains("sorry") {
                    sorry_count += 1;
                }
                let has_error_marker = lower.contains(": error:") || lower.starts_with("error:");
                match parsed {
                    ParsedLeanDiagnosticLine::Unique(diagnostic) => {
                        theorem_hits.extend(diagnostic.theorem_hits.iter().cloned());
                        let diagnostic_is_error = diagnostic.severity == "error";
                        if has_error_marker && !diagnostic_is_error {
                            let synthetic = LeanDiagnostic {
                                file: diagnostic.file.clone(),
                                line: diagnostic.line,
                                column: diagnostic.column,
                                severity: "error".into(),
                                message: line.trim().to_string(),
                                theorem_hits: diagnostic.theorem_hits.clone(),
                            };
                            diagnostics.push(diagnostic);
                            diagnostics.push(synthetic);
                        } else {
                            diagnostics.push(diagnostic);
                        }
                    }
                    ParsedLeanDiagnosticLine::Ambiguous { severity, message } => {
                        record_ambiguous_raw_diagnostic(
                            severity,
                            message,
                            line.trim(),
                            has_error_marker,
                            &mut diagnostics,
                        );
                    }
                }
            } else {
                // Every nonmatching bracket candidate goes through the same
                // original-line strict decoder before rejection; there is no
                // permissive plain-text fallback.
                match decode_lean_reader_json(line) {
                    Ok((severity, message, policy)) => record_json_lean_diagnostic(
                        severity,
                        message,
                        policy,
                        &mut diagnostics,
                        &mut theorem_hits,
                        &mut sorry_count,
                    ),
                    Err(_) => malformed_lines.push(line.to_string()),
                }
            }
            continue;
        }

        // Plain-text diagnostic fallback, retained for ordinary tool output.
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("sorry") {
            sorry_count += 1;
        }
        let has_error_marker = lower.contains(": error:") || lower.starts_with("error:");

        match parse_lean_diagnostic_line(line, trimmed, has_error_marker) {
            Some(ParsedLeanDiagnosticLine::Unique(diagnostic)) => {
                theorem_hits.extend(diagnostic.theorem_hits.iter().cloned());
                let diagnostic_is_error = diagnostic.severity == "error";
                if has_error_marker && !diagnostic_is_error {
                    let synthetic = LeanDiagnostic {
                        file: diagnostic.file.clone(),
                        line: diagnostic.line,
                        column: diagnostic.column,
                        severity: "error".into(),
                        message: trimmed.to_string(),
                        theorem_hits: diagnostic.theorem_hits.clone(),
                    };
                    diagnostics.push(diagnostic);
                    diagnostics.push(synthetic);
                } else {
                    diagnostics.push(diagnostic);
                }
                continue;
            }
            Some(ParsedLeanDiagnosticLine::Ambiguous { severity, message }) => {
                record_ambiguous_raw_diagnostic(
                    severity,
                    message,
                    trimmed,
                    has_error_marker,
                    &mut diagnostics,
                );
                continue;
            }
            None => {}
        }

        let hits = extract_theorem_hits(trimmed);
        theorem_hits.extend(hits.iter().cloned());
        if has_error_marker {
            diagnostics.push(LeanDiagnostic {
                file: None,
                line: None,
                column: None,
                severity: "error".into(),
                message: trimmed.to_string(),
                theorem_hits: hits,
            });
        } else {
            standalone_theorem_hits.extend(hits);
        }
    }

    LeanOutput {
        diagnostics,
        theorem_hits: theorem_hits.into_iter().collect(),
        standalone_theorem_hits: standalone_theorem_hits.into_iter().collect(),
        sorry_count,
        malformed_lines,
    }
}

enum ParsedLeanDiagnosticLine {
    Unique(LeanDiagnostic),
    Ambiguous { severity: String, message: String },
}

struct LeanDiagnosticCandidate<'a> {
    position: usize,
    file: &'a str,
    line: usize,
    column: usize,
    severity: &'a str,
    message: &'a str,
}

/// Extract the untrimmed message remainder when `after_severity` begins a
/// complete severity/message boundary. Legacy severities may separate the
/// message with an empty colon tail, any whitespace, or end-of-line; a colon
/// followed directly by a non-whitespace token (for example
/// `error:no space`) or an identifier continuation (for example `errors/`)
/// is not a complete boundary.
fn complete_message_after_severity_indexed(
    after_severity: &str,
    coded_close: Option<usize>,
) -> Option<&str> {
    if after_severity.is_empty() {
        return Some("");
    }
    let first = after_severity.chars().next()?;
    if first == ':' {
        let after_colons = after_severity.trim_start_matches(':');
        if after_colons.is_empty() || after_colons.chars().next().is_some_and(char::is_whitespace) {
            return Some(after_colons);
        }
        return None;
    }
    if first.is_whitespace() {
        return Some(after_severity);
    }
    if matches!(first, '(' | '[') {
        let close_index = coded_close?;
        let tail = &after_severity[close_index + 1..];
        let tail = tail.strip_prefix(':').unwrap_or(tail);
        if tail.is_empty() || tail.chars().next().is_some_and(char::is_whitespace) {
            return Some(tail);
        }
    }
    None
}

fn complete_message_after_severity(after_severity: &str) -> Option<&str> {
    let coded_close = match after_severity.chars().next() {
        Some('(') => after_severity.find(')'),
        Some('[') => after_severity.find(']'),
        _ => None,
    };
    complete_message_after_severity_indexed(after_severity, coded_close)
}

/// A bracketed filename is excluded only when it is followed by the actual
/// bracket-location grammar. An unmatched `[` in ordinary message text does
/// not hide later diagnostic boundaries.
struct DelimiterIndex(Vec<usize>);

impl DelimiterIndex {
    fn new(text: &str, needle: u8) -> Self {
        Self::with_predicate(text, |byte| byte == needle)
    }

    fn with_predicate(text: &str, mut matches: impl FnMut(u8) -> bool) -> Self {
        Self(
            text.as_bytes()
                .iter()
                .enumerate()
                .filter_map(|(index, byte)| matches(*byte).then_some(index))
                .collect(),
        )
    }

    fn runs(text: &str, needle: u8) -> Self {
        let bytes = text.as_bytes();
        let mut ends = Vec::new();
        let mut index = 0usize;
        while index < bytes.len() {
            if bytes[index] != needle {
                index += 1;
                continue;
            }
            while index < bytes.len() && bytes[index] == needle {
                index += 1;
            }
            ends.push(index);
        }
        Self(ends)
    }

    fn next(&self, at: usize) -> Option<usize> {
        let index = self.0.partition_point(|position| *position < at);
        self.0.get(index).copied()
    }

    fn contiguous_run_end(&self, start: usize) -> usize {
        let run = self.0.partition_point(|end| *end < start);
        let Some(end) = self.0.get(run).copied() else {
            return start;
        };
        let run_start = run.checked_sub(1).map_or(0, |previous| self.0[previous]);
        if start >= run_start && start < end {
            end
        } else {
            start
        }
    }
}

fn bracket_location_end(text: &str, close: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = close + 1;
    if bytes.get(index) != Some(&b':') {
        return None;
    }
    index += 1;
    let line_start = index;
    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
        index += 1;
    }
    if index == line_start || bytes.get(index) != Some(&b':') {
        return None;
    }
    let line = &text[line_start..index];
    index += 1;
    let column_start = index;
    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
        index += 1;
    }
    if index == column_start
        || bytes.get(index) != Some(&b':')
        || bytes.get(index + 1) != Some(&b' ')
    {
        return None;
    }
    let column = &text[column_start..index];
    if line.parse::<usize>().is_err() || column.parse::<usize>().is_err() {
        return None;
    }
    let severity_and_message = &text[index + 2..];
    ["error", "warning", "info"]
        .into_iter()
        .any(|severity| {
            severity_and_message
                .strip_prefix(severity)
                .and_then(|tail| tail.strip_prefix(": "))
                .is_some()
        })
        .then_some(close)
}

fn cached_bracket_location_end(
    text: &str,
    open: usize,
    closes: &DelimiterIndex,
    cache: &mut std::collections::HashMap<usize, Option<usize>>,
) -> Option<usize> {
    let close = closes.next(open)?;
    *cache
        .entry(close)
        .or_insert_with(|| bracket_location_end(text, close))
}

fn collect_lean_diagnostic_candidates(text: &str) -> Vec<LeanDiagnosticCandidate<'_>> {
    let mut candidates = Vec::new();
    let closes = DelimiterIndex::new(text, b']');
    let paren_closes = DelimiterIndex::new(text, b')');
    let slash_next = DelimiterIndex::new(text, b'/');
    let mut bracket_cache = std::collections::HashMap::new();
    let mut index = 0usize;
    while index < text.len() {
        let ch = text[index..].chars().next().expect("non-empty slice");
        if ch == '['
            && let Some(close) =
                cached_bracket_location_end(text, index, &closes, &mut bracket_cache)
        {
            index = close + 1;
            continue;
        }
        if text[index..].starts_with(": ") {
            let rest = &text[index + 2..];
            for severity in ["error", "warning", "info"] {
                let Some(after_severity) = rest.strip_prefix(severity) else {
                    continue;
                };
                let after_position = index + 2 + severity.len();
                let coded_close = match after_severity.chars().next() {
                    Some('(') => paren_closes
                        .next(after_position)
                        .map(|close| close - after_position),
                    Some('[') => closes
                        .next(after_position)
                        .map(|close| close - after_position),
                    _ => None,
                };
                if complete_message_after_severity_indexed(after_severity, coded_close).is_none() {
                    continue;
                }
                if matches!(after_severity.chars().next(), Some('(' | '['))
                    && coded_close.is_some_and(|close| {
                        slash_next
                            .next(after_position)
                            .is_some_and(|slash| slash < after_position + close)
                    })
                {
                    continue;
                }
                let message = after_severity;
                if let Some((file, line_num, column)) =
                    parse_lean_diagnostic_location(&text[..index])
                {
                    candidates.push(LeanDiagnosticCandidate {
                        position: index,
                        file,
                        line: line_num,
                        column,
                        severity,
                        message,
                    });
                }
            }
        }
        index += ch.len_utf8();
    }
    candidates
}

fn parse_legacy_coordinate(raw: &str) -> Option<usize> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

/// Parse legacy plain-text coordinates from right to left with optional
/// fields. A missing separator rejects the line, while a malformed or
/// overflowed numeric field becomes `None`.
fn parse_legacy_location(location: &str) -> Option<(&str, Option<usize>, Option<usize>)> {
    let mut parts = location.rsplitn(3, ':');
    let column = parts.next()?;
    let line = parts.next()?;
    let file = parts.next()?;
    Some((
        file,
        parse_legacy_coordinate(line),
        parse_legacy_coordinate(column),
    ))
}

fn legacy_location_has_coordinate_anchor(location: &str) -> bool {
    let trimmed = location.trim_end_matches(':');
    if trimmed.ends_with(".lean")
        || trimmed
            .rsplit_once(':')
            .is_some_and(|(prefix, _)| prefix.trim_end_matches(':').ends_with(".lean"))
    {
        return true;
    }
    let mut parts = location.rsplitn(3, ':');
    let Some(column) = parts.next() else {
        return false;
    };
    let Some(line) = parts.next() else {
        return false;
    };
    let Some(file) = parts.next() else {
        return false;
    };
    !file.is_empty()
        && (file.trim_end_matches(':').ends_with(".lean")
            || [line, column].into_iter().any(|coordinate| {
                !coordinate.is_empty() && coordinate.bytes().all(|byte| byte.is_ascii_digit())
            }))
}

/// Pre-U38 plain-text header: first `": "` split, then a severity token
/// recognised with `starts_with` (including `errors`, `error123`, and
/// `error(...)`).
fn parse_legacy_plain_header(line_trim_start: &str) -> Option<(&str, &str, &str)> {
    let (location, rest) = line_trim_start.split_once(": ")?;
    let (severity, after_severity) = ["error", "warning", "info"]
        .into_iter()
        .find_map(|severity| rest.strip_prefix(severity).map(|after| (severity, after)))?;
    Some((location, severity, after_severity))
}

fn legacy_message(after_severity: &str) -> String {
    after_severity.trim_start_matches(':').trim().to_string()
}

fn complete_legacy_message(after_severity: &str) -> String {
    after_severity
        .trim_start_matches(':')
        .trim_start()
        .to_string()
}

/// Restore the pre-U38 plain-text recognition semantics: first `": "` split,
/// severity token `starts_with` at the start of the remainder independent of
/// strict boundary/location validation, legacy message trimming (including
/// tabs and empty messages), and legacy optional line/column fields.
fn parse_baseline_lean_diagnostic_line(line_trim_start: &str) -> Option<LeanDiagnostic> {
    let (location, severity, after_severity) = parse_legacy_plain_header(line_trim_start)?;
    let message = legacy_message(after_severity);
    let theorem_hits = extract_theorem_hits(&message);
    let (file, line_number, column) = parse_legacy_location(location)?;
    Some(LeanDiagnostic {
        file: Some(file.to_string()),
        line: line_number,
        column,
        severity: severity.into(),
        message,
        theorem_hits,
    })
}

struct LegacySeverityBoundary<'a> {
    position: usize,
    severity: &'a str,
    complete_message: &'a str,
    path_competition: bool,
    coded: bool,
    complete_marker: bool,
}

fn legacy_after_is_path_competition(after_severity: &str, coded_close: Option<usize>) -> bool {
    if matches!(after_severity.chars().next(), Some('(' | '[')) {
        let Some(close) = coded_close else {
            return after_severity.contains('/');
        };
        if after_severity[..close].contains('/') {
            return true;
        }
        if complete_message_after_severity_indexed(after_severity, Some(close)).is_some() {
            return false;
        }
        return after_severity[close + 1..]
            .trim_start_matches(':')
            .split_whitespace()
            .next()
            .unwrap_or("")
            .contains('/');
    }
    if complete_message_after_severity(after_severity).is_some() {
        return false;
    }
    let token = after_severity
        .trim_start_matches(':')
        .split_whitespace()
        .next()
        .unwrap_or("");
    token.contains('/')
}

/// Collect legacy severity tokens after top-level `": "` separators, ignoring
/// bracketed filename contents.
fn collect_legacy_severity_boundaries(text: &str) -> Vec<LegacySeverityBoundary<'_>> {
    let mut boundaries = Vec::new();
    let closes = DelimiterIndex::new(text, b']');
    let paren_closes = DelimiterIndex::new(text, b')');
    let slash_next = DelimiterIndex::new(text, b'/');
    let whitespace_next = DelimiterIndex::with_predicate(text, |byte| byte.is_ascii_whitespace());
    let colon_next = DelimiterIndex::runs(text, b':');
    let mut bracket_cache = std::collections::HashMap::new();
    let mut coded_path_cache = std::collections::HashMap::new();
    let mut index = 0usize;
    while index < text.len() {
        let ch = text[index..].chars().next().expect("non-empty slice");
        if ch == '['
            && let Some(close) =
                cached_bracket_location_end(text, index, &closes, &mut bracket_cache)
        {
            index = close + 1;
            continue;
        }
        if ch == ':' {
            let after_colon = &text[index + 1..];
            let rest = after_colon.trim_start();
            let rest_position = index + 1 + (after_colon.len() - rest.len());
            if let Some(severity) = ["error", "warning", "info"].into_iter().find(|severity| {
                rest.get(..severity.len())
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(severity))
            }) {
                let after_severity = &rest[severity.len()..];
                let after_position = rest_position + severity.len();
                let first = after_severity.chars().next();
                let coded_close_absolute = match first {
                    Some('(') => paren_closes.next(after_position),
                    Some('[') => closes.next(after_position),
                    _ => None,
                };
                let path_competition = if matches!(first, Some('(' | '[')) {
                    if let Some(close) = coded_close_absolute {
                        if slash_next
                            .next(after_position)
                            .is_some_and(|slash| slash < close)
                        {
                            true
                        } else {
                            *coded_path_cache.entry(close).or_insert_with(|| {
                                if complete_message_after_severity_indexed(
                                    after_severity,
                                    Some(close - after_position),
                                )
                                .is_some()
                                {
                                    return false;
                                }
                                let tail_position = if text.as_bytes().get(close + 1) == Some(&b':')
                                {
                                    colon_next.contiguous_run_end(close + 1)
                                } else {
                                    close + 1
                                };
                                let token_end =
                                    whitespace_next.next(tail_position).unwrap_or(text.len());
                                slash_next
                                    .next(tail_position)
                                    .is_some_and(|slash| slash < token_end)
                            })
                        }
                    } else {
                        slash_next.next(after_position).is_some()
                    }
                } else if complete_message_after_severity(after_severity).is_some() {
                    false
                } else {
                    let token_end = whitespace_next.next(after_position).unwrap_or(text.len());
                    slash_next
                        .next(after_position)
                        .is_some_and(|slash| slash < token_end)
                };
                boundaries.push(LegacySeverityBoundary {
                    position: index,
                    severity,
                    complete_message: after_severity,
                    path_competition,
                    coded: matches!(first, Some('(' | '[')),
                    complete_marker: after_severity
                        .chars()
                        .next()
                        .is_some_and(|ch| matches!(ch, ':' | '(' | '[') || ch.is_whitespace()),
                });
            }
        }
        index += ch.len_utf8();
    }
    boundaries
}

fn has_competing_boundaries(message: &str) -> bool {
    !collect_lean_diagnostic_candidates(message).is_empty()
}

fn outer_ambiguous_candidate<'a>(
    candidates: &[LeanDiagnosticCandidate<'a>],
) -> Option<(&'a str, &'a str)> {
    candidates
        .iter()
        .min_by_key(|candidate| candidate.position)
        .map(|candidate| (candidate.severity, candidate.message))
}

fn record_ambiguous_raw_diagnostic(
    severity: String,
    message: String,
    raw_line: &str,
    has_error_marker: bool,
    diagnostics: &mut Vec<LeanDiagnostic>,
) {
    let diagnostic = LeanDiagnostic {
        file: None,
        line: None,
        column: None,
        severity,
        message,
        theorem_hits: Vec::new(),
    };
    let diagnostic_is_error = diagnostic.severity == "error";
    if has_error_marker && !diagnostic_is_error {
        let synthetic = LeanDiagnostic {
            file: None,
            line: None,
            column: None,
            severity: "error".into(),
            message: raw_line.to_string(),
            theorem_hits: Vec::new(),
        };
        diagnostics.push(diagnostic);
        diagnostics.push(synthetic);
    } else {
        diagnostics.push(diagnostic);
    }
}

fn parse_bracket_diagnostic_line(line: &str) -> Option<ParsedLeanDiagnosticLine> {
    let rest = line.strip_prefix('[')?;
    let close = rest.find(']')?;
    let inner = &rest[..close];
    if inner.is_empty() || inner.contains('"') {
        return None;
    }
    let rest = rest[close + 1..].strip_prefix(':')?;
    let (line_digits, rest) = rest.split_once(':')?;
    if line_digits.is_empty() || !line_digits.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let (column_digits, rest) = rest.split_once(": ")?;
    if column_digits.is_empty() || !column_digits.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let (severity, message) = ["error", "warning", "info"]
        .into_iter()
        .find_map(|severity| {
            rest.strip_prefix(severity)
                .and_then(|tail| tail.strip_prefix(": "))
                .map(|message| (severity, message))
        })?;
    // Parse coordinates before any nested-boundary classification so an
    // overflowed bracketed location retains baseline malformed behavior.
    let line_number: Option<usize> = line_digits.parse().ok();
    let column: Option<usize> = column_digits.parse().ok();
    let (Some(line_number), Some(column)) = (line_number, column) else {
        return None;
    };
    // Scan only the outer message, never the bracketed filename contents.
    if has_competing_boundaries(message) {
        return Some(ParsedLeanDiagnosticLine::Ambiguous {
            severity: severity.into(),
            message: message.to_string(),
        });
    }
    let message = message.to_string();
    let theorem_hits = extract_theorem_hits(&message);
    Some(ParsedLeanDiagnosticLine::Unique(LeanDiagnostic {
        file: Some(format!("[{inner}]")),
        line: Some(line_number),
        column: Some(column),
        severity: severity.into(),
        message,
        theorem_hits,
    }))
}

fn parse_lean_diagnostic_line(
    raw_line: &str,
    trimmed_line: &str,
    has_error_marker: bool,
) -> Option<ParsedLeanDiagnosticLine> {
    let scan_line = raw_line.trim_start();
    let baseline_diagnostic = parse_baseline_lean_diagnostic_line(trimmed_line);
    let baseline_severity = baseline_diagnostic
        .as_ref()
        .map(|diagnostic| diagnostic.severity.clone());
    let policy_severity = |severity: &str| {
        baseline_severity.clone().unwrap_or_else(|| {
            if has_error_marker {
                "error"
            } else if severity == "error" {
                "warning"
            } else {
                severity
            }
            .to_string()
        })
    };
    let candidates = collect_lean_diagnostic_candidates(scan_line);
    if !candidates.is_empty()
        && let Some((outer_severity, after_severity)) = ["error", "warning", "info", "note"]
            .into_iter()
            .find_map(|severity| {
                scan_line
                    .get(..severity.len())
                    .filter(|prefix| prefix.eq_ignore_ascii_case(severity))
                    .map(|_| (severity, &scan_line[severity.len()..]))
            })
            .filter(|(severity, tail)| {
                tail.starts_with(':')
                    || (*severity == "error"
                        && tail.chars().next().is_some_and(char::is_whitespace))
                    || matches!(tail.chars().next(), Some('(' | '['))
            })
    {
        return Some(ParsedLeanDiagnosticLine::Ambiguous {
            severity: baseline_diagnostic.as_ref().map_or_else(
                || {
                    if has_error_marker {
                        "error"
                    } else if outer_severity == "error" {
                        "warning"
                    } else {
                        outer_severity
                    }
                    .to_string()
                },
                |diagnostic| diagnostic.severity.clone(),
            ),
            message: after_severity
                .trim_start_matches(':')
                .trim_start()
                .to_string(),
        });
    }

    let legacy_boundaries: Vec<_> = collect_legacy_severity_boundaries(scan_line)
        .into_iter()
        .filter(|boundary| {
            (boundary.coded && boundary.path_competition)
                || legacy_location_has_coordinate_anchor(&scan_line[..boundary.position])
        })
        .collect();
    if let Some(earliest_candidate) = candidates.iter().map(|candidate| candidate.position).min()
        && let Some(boundary) = legacy_boundaries
            .iter()
            .filter(|boundary| {
                boundary.position < earliest_candidate
                    && boundary.complete_marker
                    && !(boundary.coded && boundary.path_competition)
            })
            .min_by_key(|boundary| boundary.position)
    {
        return Some(ParsedLeanDiagnosticLine::Ambiguous {
            severity: baseline_diagnostic.as_ref().map_or_else(
                || {
                    if has_error_marker {
                        "error"
                    } else if boundary.severity == "error" {
                        "warning"
                    } else {
                        boundary.severity
                    }
                    .to_string()
                },
                |diagnostic| diagnostic.severity.clone(),
            ),
            message: boundary
                .complete_message
                .trim_start_matches(':')
                .trim_start()
                .to_string(),
        });
    }

    if let Some(diagnostic) = baseline_diagnostic {
        let raw_start = raw_line.trim_start();
        if let Some((_, severity, after_severity)) = parse_legacy_plain_header(raw_start) {
            let complete_message = complete_legacy_message(after_severity);
            let coded_close = match after_severity.chars().next() {
                Some('(') => after_severity.find(')'),
                Some('[') => after_severity.find(']'),
                _ => None,
            };
            if legacy_after_is_path_competition(after_severity, coded_close)
                || has_competing_boundaries(&complete_message)
            {
                return Some(ParsedLeanDiagnosticLine::Ambiguous {
                    severity: severity.to_string(),
                    message: complete_message,
                });
            }
        }
        return Some(ParsedLeanDiagnosticLine::Unique(diagnostic));
    }

    if candidates.is_empty() {
        return None;
    }
    if candidates.len() == 1 {
        let candidate = &candidates[0];
        if let Some(boundary) = legacy_boundaries
            .iter()
            .find(|boundary| !boundary.path_competition)
        {
            if boundary.position != candidate.position
                || boundary.severity != candidate.severity
                || boundary.complete_message.trim_start_matches(':').trim()
                    != candidate.message.trim_start_matches(':').trim()
            {
                return None;
            }
            if legacy_boundaries
                .iter()
                .any(|boundary| boundary.position < candidate.position && boundary.path_competition)
            {
                return Some(ParsedLeanDiagnosticLine::Ambiguous {
                    severity: policy_severity(candidate.severity),
                    message: candidate
                        .message
                        .trim_start_matches(':')
                        .trim_start()
                        .to_string(),
                });
            }
        } else if !legacy_boundaries.is_empty() {
            return None;
        }
        let message = candidate.message.trim_start_matches(':').trim().to_string();
        let theorem_hits = extract_theorem_hits(&message);
        return Some(ParsedLeanDiagnosticLine::Unique(LeanDiagnostic {
            file: Some(candidate.file.to_string()),
            line: Some(candidate.line),
            column: Some(candidate.column),
            severity: policy_severity(candidate.severity),
            message,
            theorem_hits,
        }));
    }
    let (severity, message) = outer_ambiguous_candidate(&candidates)?;
    Some(ParsedLeanDiagnosticLine::Ambiguous {
        severity: policy_severity(severity),
        message: message.trim_start_matches(':').trim_start().to_string(),
    })
}

fn parse_lean_diagnostic_location(location: &str) -> Option<(&str, usize, usize)> {
    let (file_and_line, column) = location.rsplit_once(':')?;
    if column.is_empty() || !column.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let (file, line) = file_and_line.rsplit_once(':')?;
    if file.is_empty() || line.is_empty() || !line.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((file, line.parse().ok()?, column.parse().ok()?))
}

struct LeanTokenIter<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> LeanTokenIter<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, pos: 0 }
    }

    fn next_token(&mut self) -> Option<&'a str> {
        let len = self.text.len();
        loop {
            if self.pos >= len {
                return None;
            }
            let ch = self.text[self.pos..].chars().next()?;
            if is_lean_separator(ch) {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        let start = self.pos;
        let mut in_quote = false;
        while self.pos < len {
            let ch = self.text[self.pos..].chars().next()?;
            if in_quote {
                self.pos += ch.len_utf8();
                if ch == '»' {
                    in_quote = false;
                }
                continue;
            }
            if ch == '«' {
                in_quote = true;
                self.pos += ch.len_utf8();
            } else if is_lean_separator(ch) {
                break;
            } else {
                self.pos += ch.len_utf8();
            }
        }
        Some(&self.text[start..self.pos])
    }
}

fn is_lean_separator(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, ',' | ';' | '(' | ')' | '[' | ']')
}

fn normalize_legacy_token(raw: &str) -> &str {
    let mut token = raw;
    loop {
        let trimmed = token.trim_end_matches(['.', ',', ';', ':']);
        if trimmed.len() != token.len() {
            token = trimmed;
        }
        let mut unwrapped = None;
        for quote in ['`', '"', '\''] {
            if token.starts_with(quote) && token.ends_with(quote) && token.len() >= 2 {
                let start = quote.len_utf8();
                let end = token.len() - quote.len_utf8();
                if start <= end {
                    unwrapped = Some(&token[start..end]);
                    break;
                }
            }
        }
        if let Some(inner) = unwrapped {
            token = inner;
        } else {
            break;
        }
    }
    token
}

/// Lean 4 `isLetterLike` ranges, transcribed from Lean's `LeanDefs.lean`
/// (`isLetterLike`, `isSubScriptAlnum`, `isIdFirst`, `isIdRest`). This includes
/// Greek/Polytonic Greek (e.g. `϶` U+03F6 and `᾽` U+1FBD), the Letterlike
/// Symbols block containing `℘`, Latin-1/Extended-A letters, mathematical
/// script/double-struck/Fraktur letters, and Lean's subscript alphanumerics.
fn is_lean_letter_like(ch: char) -> bool {
    let c = ch as u32;
    ((0x3b1..=0x3c9).contains(&c) && c != 0x3bb)
        || ((0x391..=0x3a9).contains(&c) && c != 0x3a0 && c != 0x3a3)
        || (0x3ca..=0x3fb).contains(&c)
        || (0x1f00..=0x1ffe).contains(&c)
        || (0x2100..=0x214f).contains(&c)
        || (0x1d49c..=0x1d59f).contains(&c)
        || ((0x00c0..=0x00ff).contains(&c) && c != 0x00d7 && c != 0x00f7)
        || (0x0100..=0x017f).contains(&c)
}

fn is_lean_subscript_alnum(ch: char) -> bool {
    let c = ch as u32;
    (0x2080..=0x2089).contains(&c)
        || (0x2090..=0x209c).contains(&c)
        || (0x1d62..=0x1d6a).contains(&c)
        || c == 0x2c7c
}

fn is_lean_id_first(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || is_lean_letter_like(ch)
}

fn is_lean_id_rest(ch: char) -> bool {
    ch.is_ascii_alphanumeric()
        || matches!(ch, '_' | '\'' | '!' | '?')
        || is_lean_letter_like(ch)
        || is_lean_subscript_alnum(ch)
}

/// Visit each normalized component of a Lean reference token without
/// allocating. Quoted components may contain any character allowed by the
/// exporter's raw-name domain (including `«`); closing `»` remains the
/// delimiter and mismatched nesting is rejected by the trailing syntax check.
fn scan_lean_reference_components<'a>(
    token: &'a str,
    mut visit: impl FnMut(&'a str),
) -> Option<()> {
    if token.is_empty() {
        return None;
    }
    let len = token.len();
    let mut index = 0usize;
    let mut components = 0usize;
    while index < len {
        let ch = token[index..].chars().next()?;
        if ch == '«' {
            index += ch.len_utf8();
            let start = index;
            let mut closed = false;
            while index < len {
                let current = token[index..].chars().next()?;
                if current == '»' {
                    closed = true;
                    let content = &token[start..index];
                    index += current.len_utf8();
                    if content.is_empty() {
                        return None;
                    }
                    visit(content);
                    components += 1;
                    break;
                }
                index += current.len_utf8();
            }
            if !closed {
                return None;
            }
            if index == len {
                break;
            }
            let next = token[index..].chars().next()?;
            if next != '.' {
                return None;
            }
            index += next.len_utf8();
            if index == len {
                return None;
            }
        } else if ch == '»' || ch == '.' {
            return None;
        } else {
            let start = index;
            while index < len {
                let current = token[index..].chars().next()?;
                if current == '.' {
                    break;
                }
                let allowed = if index == start {
                    is_lean_id_first(current)
                } else {
                    is_lean_id_rest(current)
                };
                if allowed {
                    index += current.len_utf8();
                } else {
                    return None;
                }
            }
            let content = &token[start..index];
            if content.is_empty() {
                return None;
            }
            visit(content);
            components += 1;
            if index == len {
                break;
            }
            index += 1;
            if index == len {
                return None;
            }
        }
    }
    (components > 0).then_some(())
}

fn reference_valid_and_has_underscore(token: &str) -> Option<bool> {
    let mut has_underscore = false;
    scan_lean_reference_components(token, |component| {
        if component.contains('_') {
            has_underscore = true;
        }
    })?;
    Some(has_underscore)
}

fn parse_lean_reference_components(token: &str) -> Option<Vec<String>> {
    let mut components = Vec::new();
    scan_lean_reference_components(token, |component| {
        components.push(component.to_string());
    })?;
    Some(components)
}

fn extract_theorem_hits(text: &str) -> Vec<String> {
    let mut hits: BTreeSet<&str> = BTreeSet::new();
    let mut previous_was_keyword = false;
    let mut tokens = LeanTokenIter::new(text);
    while let Some(raw) = tokens.next_token() {
        let normalized = normalize_legacy_token(raw);
        if previous_was_keyword && reference_valid_and_has_underscore(normalized).is_some() {
            hits.insert(normalized);
        }
        previous_was_keyword = matches!(normalized, "theorem" | "declaration" | "sorry")
            && reference_valid_and_has_underscore(normalized).is_some();
    }

    if hits.is_empty() {
        let mut tokens = LeanTokenIter::new(text);
        while let Some(raw) = tokens.next_token() {
            let normalized = normalize_legacy_token(raw);
            if reference_valid_and_has_underscore(normalized) == Some(true) {
                hits.insert(normalized);
            }
        }
    }

    hits.into_iter().map(str::to_string).collect()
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
    deadline_at: Instant,
    hooks: &mut RunHooks,
) -> Option<String> {
    if let Some(hook) = hooks.on_probe_deadline.as_mut() {
        hook(deadline_at);
    }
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
        let directory = crate::fixture::claim_unique("runner-unit-snapshot", |id| {
            let base = format!("karpal-verify-snapshot-unit-{}", std::process::id());
            std::env::temp_dir().join(crate::fixture::candidate_name(&base, id))
        });
        let mut hooks = RunHooks::default();
        let (first, first_guard) =
            create_snapshot_file_in(&directory, b"bytes", digest, "input.smt2", &mut hooks)
                .expect("first snapshot should be written");
        let (second, second_guard) =
            create_snapshot_file_in(&directory, b"bytes", digest, "input.smt2", &mut hooks)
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
        drop(first_guard);
        drop(second_guard);
        assert!(!first.exists());
        assert!(!second.exists());
    }

    fn fixture_guard(label: &str) -> crate::fixture::OwnedFixtureDir {
        let pid = std::process::id();
        crate::fixture::claim_unique("runner-guard", |id| {
            std::env::temp_dir().join(format!("karpal-verify-runner-guard-{label}-{pid}-{id}"))
        })
    }

    #[cfg(unix)]
    #[test]
    fn fixture_guard_rejects_replacement_identity() {
        let parent = fixture_guard("replacement-parent");
        let root = crate::fixture::claim_unique("runner-guard", |id| {
            parent.path().join(format!("root-{id}"))
        });
        let path = root.path().to_path_buf();
        let moved = parent.path().join("moved-original");
        assert!(!moved.exists());
        fs::rename(&path, &moved).expect("claimed root should move");
        fs::create_dir(&path).expect("replacement directory should be created");
        fs::write(path.join("not-owned"), b"keep").expect("replacement sentinel should write");
        drop(root);
        assert_eq!(
            fs::read(path.join("not-owned")).expect("replacement sentinel must survive"),
            b"keep"
        );
        assert!(moved.is_dir(), "renamed original root must survive");
    }

    #[cfg(unix)]
    #[test]
    fn fixture_guard_rejects_symlink_identity() {
        use std::os::unix::fs::symlink;
        let parent = fixture_guard("symlink-parent");
        let root = crate::fixture::claim_unique("runner-guard", |id| {
            parent.path().join(format!("root-{id}"))
        });
        let path = root.path().to_path_buf();
        let moved = parent.path().join("moved-original");
        let target = parent.path().join("target");
        assert!(!moved.exists());
        assert!(!target.exists());
        fs::rename(&path, &moved).expect("claimed root should move");
        fs::create_dir(&target).expect("symlink target should be created");
        fs::write(target.join("not-owned"), b"keep").expect("target sentinel should write");
        symlink(&target, &path).expect("replacement symlink should be created");
        drop(root);
        assert_eq!(
            fs::read(target.join("not-owned")).expect("target sentinel must survive"),
            b"keep"
        );
        assert!(
            fs::symlink_metadata(&path)
                .expect("planted symlink should remain")
                .file_type()
                .is_symlink()
        );
        assert!(moved.is_dir(), "renamed original root must survive");
    }

    #[cfg(unix)]
    #[test]
    fn fixture_guard_rejects_reused_inode_replacement() {
        let parent = fixture_guard("inode-parent");
        let root = crate::fixture::claim_unique("runner-guard", |id| {
            parent.path().join(format!("root-{id}"))
        });
        let path = root.path().to_path_buf();
        fs::remove_dir(&path).expect("claimed empty root should be removed");
        fs::create_dir(&path).expect("replacement at same path should be created");
        fs::write(path.join("not-owned"), b"keep").expect("replacement sentinel should write");
        drop(root);
        assert_eq!(
            fs::read(path.join("not-owned")).expect("replacement sentinel must survive"),
            b"keep"
        );
    }

    #[cfg(unix)]
    #[test]
    fn fixture_guard_fails_closed_without_handle_identity() {
        let parent = fixture_guard("fail-closed-parent");
        let root = crate::fixture::claim_unique_without_handle_identity("runner-guard", |id| {
            parent.path().join(format!("root-{id}"))
        });
        let path = root.path().to_path_buf();
        let marker = root.marker_path().to_path_buf();
        fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
        drop(root);
        assert!(path.is_dir(), "cleanup must fail closed");
        assert_eq!(
            fs::read(path.join("owned-file")).expect("owned data must survive"),
            b"owned"
        );
        assert!(marker.is_file(), "ownership marker must survive");
    }

    #[cfg(not(unix))]
    #[test]
    fn fixture_guard_fails_closed_on_non_unix() {
        let root = fixture_guard("non-unix");
        let path = root.path().to_path_buf();
        let marker = root.marker_path().to_path_buf();
        fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
        drop(root);
        assert!(path.is_dir(), "non-Unix must not recursively clean up");
        assert!(marker.is_file(), "ownership marker must survive");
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

    #[cfg(unix)]
    #[test]
    fn successful_smt_result_can_yield_certificate() {
        use std::os::unix::fs::PermissionsExt;
        let obligation = Obligation::associativity(
            "sum_assoc",
            crate::Origin::new("karpal-core", "Semigroup for i32"),
            crate::Sort::Int,
            "combine",
        );
        let expected_script = concat!(
            "; obligation: sum_assoc\n",
            "; property: associativity\n",
            "; origin: karpal-core::Semigroup for i32 [associativity]\n",
            "(set-logic ALL)\n",
            "(declare-fun combine (Int Int) Int)\n",
            "(declare-const x0 Int)\n",
            "(declare-const x1 Int)\n",
            "(declare-const x2 Int)\n",
            "; ask the solver for a counterexample to the law\n",
            "(assert (not (= (combine (combine x0 x1) x2) (combine x0 (combine x1 x2)))))\n",
            "(check-sat)\n",
            "(get-model)",
        );
        assert_eq!(
            expected_script.len(),
            377,
            "the genuine associativity SMT script must be exactly 377 bytes"
        );
        assert_eq!(
            crate::export_smt_obligation(&obligation).expect("valid associativity export"),
            expected_script,
            "exporter must emit the exact genuine associativity script"
        );

        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the epoch")
            .as_nanos();
        let root = crate::fixture::claim_unique("runner-cert", |attempt| {
            std::env::temp_dir().join(format!(
                "karpal-verify-runner-unit-cert-{pid}-{attempt}-{nanos}"
            ))
        });
        let bundle = crate::ObligationBundle::new(
            "runner_certificate",
            crate::Origin::new("karpal-core", "Semigroup for i32"),
        )
        .with(obligation.clone());
        let script = root.path().join("solver.sh");
        fs::write(
            &script,
            b"#!/bin/sh\ncase \"$1\" in --version|-version) echo 'Z3 4.13.0'; exit 0;; esac\ncat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
        )
        .expect("script");
        let mut permissions = fs::metadata(&script).expect("meta").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).expect("chmod");
        let batch = crate::write_bundle_artifacts(
            &bundle,
            &crate::ArtifactLayout::new(root.path()),
            "KarpalVerify",
            &crate::SmtConfig::new(script.to_str().expect("utf8")),
            &crate::LeanConfig::default(),
        )
        .expect("writer-issued artifacts");
        let plan = batch
            .plan(CommandKind::Smt, 0)
            .expect("writer-issued SMT plan")
            .clone();
        let record = batch
            .record(crate::ArtifactKind::Smt, 0)
            .expect("writer-issued SMT record");
        assert!(
            record.path.ends_with("0000-sum_assoc.smt2"),
            "unexpected writer artifact path: {}",
            record.path
        );
        let input = PathBuf::from(&record.path);
        assert_eq!(plan.input_files, vec![record.path.clone()]);
        let bytes = fs::read(&input).expect("writer-issued script readable");
        assert_eq!(
            bytes,
            expected_script.as_bytes(),
            "writer must emit the exact genuine associativity script"
        );
        assert_eq!(bytes.len(), 377);
        let digest = sha256_hex(&bytes);
        let binding = plan.binding.as_ref().expect("writer plan is bound");
        assert_eq!(
            binding.statement_digests(),
            [obligation_digest(&obligation)].as_slice()
        );
        assert_eq!(binding.input_digests(), [digest].as_slice());

        let result = LocalProcessRunner::new().run(&plan);
        crate::execution::assert_smt(
            &result,
            ExecutionStatus::Unsat,
            crate::execution::SMT_UNSAT,
            "runner certificate control",
        );
        crate::execution::assert_trusted_success(&result, "runner certificate control");
        let cert = result
            .certificate_for(0, &obligation)
            .expect("bound statement should not error")
            .expect("successful result should yield certificate");
        assert_eq!(cert.backend, "smtlib2");
        assert_eq!(cert.artifact_path.as_deref(), Some(record.path.as_str()));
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
    fn lean_identifier_grammar_matches_lean_letterlike_and_rest_ranges() {
        for ch in ['϶', '᾽', '℘', 'α', 'ω', 'Α', 'Ω', 'À', 'ā', '₁', 'ₐ', 'ᵢ'] {
            assert!(
                is_lean_letter_like(ch) || is_lean_subscript_alnum(ch),
                "{ch:?} should be accepted by Lean identifier grammar"
            );
        }
        for excluded in ['λ', 'Π', 'Σ', '×', '÷'] {
            assert!(
                !is_lean_letter_like(excluded),
                "{excluded:?} is excluded by Lean isLetterLike"
            );
        }
        assert!(is_lean_id_first('϶'));
        assert!(is_lean_id_first('᾽'));
        assert!(is_lean_id_first('℘'));
        for excluded in ['λ', 'Π', 'Σ', '×', '÷', '中'] {
            assert!(!is_lean_id_first(excluded), "{excluded:?} at id start");
            assert!(!is_lean_id_rest(excluded), "{excluded:?} at id rest");
        }
        for subscript in ['₁', 'ₐ', 'ᵢ'] {
            assert!(!is_lean_id_first(subscript), "{subscript:?} at id start");
            assert!(is_lean_id_rest(subscript), "{subscript:?} at id rest");
        }
        assert!(!is_lean_id_first('1'));
        assert!(is_lean_id_rest('1'));
        assert!(is_lean_id_rest('!'));
        assert!(is_lean_id_rest('?'));
        assert!(is_lean_id_rest('\''));
        assert!(is_lean_id_rest('϶'));
        assert!(is_lean_id_rest('᾽'));
        assert!(is_lean_id_rest('₁'));
    }

    #[test]
    fn nonmatching_bracket_candidates_use_shared_strict_decoder() {
        let reset = || LEAN_READER_DECODE_CALLS.with(|calls| calls.set(0));
        let count = || LEAN_READER_DECODE_CALLS.with(|calls| calls.get());

        reset();
        let invalid = parse_lean_output("[f]:1:x: error: failed", "");
        assert_eq!(invalid.malformed_count(), 1);
        assert_eq!(invalid.error_count(), 1);
        assert!(invalid.diagnostics.is_empty());
        assert_eq!(
            count(),
            1,
            "nonmatching bracket candidate must invoke decoder"
        );

        reset();
        let root_array = parse_lean_output(r#"[{"severity":"error","message":"failed"}]"#, "");
        assert_eq!(root_array.malformed_count(), 1);
        assert_eq!(root_array.error_count(), 1);
        assert!(root_array.diagnostics.is_empty());
        assert_eq!(count(), 1, "root array candidate must invoke decoder");

        reset();
        let leading = parse_lean_output(" [f]:1:2: error: failed", "");
        assert_eq!(leading.malformed_count(), 1);
        assert_eq!(leading.error_count(), 1);
        assert_eq!(count(), 1, "anchored bracket mismatch must invoke decoder");

        reset();
        let valid_bracket = parse_lean_output("[f]:1:2: error: failed", "");
        assert_eq!(valid_bracket.malformed_count(), 0);
        assert_eq!(valid_bracket.error_count(), 1);
        assert_eq!(valid_bracket.diagnostics.len(), 1);
        assert_eq!(valid_bracket.diagnostics[0].line, Some(1));
        assert_eq!(valid_bracket.diagnostics[0].column, Some(2));
        assert_eq!(
            count(),
            0,
            "valid bracket diagnostic must not hit JSON decoder"
        );

        reset();
        let json_object = parse_lean_output(r#"{"severity":"info","message":"ok"}"#, "");
        assert_eq!(json_object.malformed_count(), 0);
        assert_eq!(json_object.error_count(), 0);
        assert_eq!(json_object.diagnostics.len(), 1);
        assert_eq!(count(), 1, "object candidate uses the same shared decoder");

        reset();
        let bom = parse_lean_output(
            "\u{feff}{\"severity\":\"error\",\"message\":\"failed\"}",
            "",
        );
        assert_eq!(bom.malformed_count(), 1);
        assert_eq!(bom.error_count(), 1);
        assert_eq!(count(), 1, "BOM candidate uses the same shared decoder");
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
    fn ambiguous_plain_diagnostic_boundaries_preserve_complete_outer_message() {
        for line in [
            "N.lean:5:1: error: see /src/M.lean:5:1: error: inner text",
            "N.lean:5:1: error: see /src/M.lean:5:1: warning: inner text",
            "M.lean:5:1: error: see /src/N.lean:5:1: error: theorem «M».«same» failed",
        ] {
            let parsed = parse_lean_output(line, "");
            assert_eq!(parsed.error_count(), 1, "{line:?}");
            assert_eq!(parsed.malformed_count(), 0, "{line:?}");
            assert_eq!(parsed.diagnostics.len(), 1, "{line:?}");
            let diagnostic = &parsed.diagnostics[0];
            assert_eq!(diagnostic.file, None, "{line:?}");
            assert_eq!(diagnostic.line, None, "{line:?}");
            assert_eq!(diagnostic.column, None, "{line:?}");
            assert_eq!(diagnostic.severity, "error", "{line:?}");
            assert_eq!(
                diagnostic.message,
                line.split_once(": error: ").expect("outer boundary").1,
                "{line:?}"
            );
            assert!(diagnostic.theorem_hits.is_empty(), "{line:?}");
            assert!(parsed.theorem_hits.is_empty(), "{line:?}");
        }
    }

    #[test]
    fn legacy_severity_forms_without_colon_preserve_messages() {
        for (line, severity, message) in [
            ("N.lean:5:1: error", "error", ""),
            ("N.lean:5:1: error type mismatch", "error", "type mismatch"),
            ("N.lean:5:1: warning", "warning", ""),
            (
                "N.lean:5:1: warning type mismatch",
                "warning",
                "type mismatch",
            ),
            ("N.lean:5:1: info", "info", ""),
            ("N.lean:5:1: info type mismatch", "info", "type mismatch"),
            (
                "N.lean:5:1: error: reported: warning: inner text",
                "error",
                "reported: warning: inner text",
            ),
        ] {
            let parsed = parse_lean_output(line, "");
            assert_eq!(parsed.diagnostics.len(), 1, "{line:?}");
            assert_eq!(
                parsed.error_count(),
                usize::from(severity == "error"),
                "{line:?}"
            );
            let diagnostic = &parsed.diagnostics[0];
            assert_eq!(diagnostic.file.as_deref(), Some("N.lean"), "{line:?}");
            assert_eq!(diagnostic.line, Some(5), "{line:?}");
            assert_eq!(diagnostic.column, Some(1), "{line:?}");
            assert_eq!(diagnostic.severity, severity, "{line:?}");
            assert_eq!(diagnostic.message, message, "{line:?}");
        }
    }

    #[test]
    fn baseline_plain_recognition_accepts_legacy_severity_and_optional_coordinates() {
        let cases = [
            (
                "N.lean:5:1: error(lean.unknownIdentifier): Unknown identifier `x`",
                Some("N.lean"),
                Some(5),
                Some(1),
                "error",
                "(lean.unknownIdentifier): Unknown identifier `x`",
            ),
            (
                "N.lean:5:1: error:no space",
                Some("N.lean"),
                Some(5),
                Some(1),
                "error",
                "no space",
            ),
            (
                "N.lean:5:1: error[code]: bad",
                Some("N.lean"),
                Some(5),
                Some(1),
                "error",
                "[code]: bad",
            ),
            (
                "N.lean:5:x: error type mismatch",
                Some("N.lean"),
                Some(5),
                None,
                "error",
                "type mismatch",
            ),
            (
                "N.lean:5:18446744073709551616: error type mismatch",
                Some("N.lean"),
                Some(5),
                None,
                "error",
                "type mismatch",
            ),
        ];
        for (line, file, line_number, column, severity, message) in cases {
            let parsed = parse_lean_output(line, "");
            assert_eq!(parsed.diagnostics.len(), 1, "{line:?}");
            assert_eq!(parsed.error_count(), 1, "{line:?}");
            assert_eq!(parsed.malformed_count(), 0, "{line:?}");
            let diagnostic = &parsed.diagnostics[0];
            assert_eq!(diagnostic.file.as_deref(), file, "{line:?}");
            assert_eq!(diagnostic.line, line_number, "{line:?}");
            assert_eq!(diagnostic.column, column, "{line:?}");
            assert_eq!(diagnostic.severity, severity, "{line:?}");
            assert_eq!(diagnostic.message, message, "{line:?}");
        }

        let legacy_tab =
            parse_lean_output("N.lean:5:1: error\tsee /src/M.lean:5:1: warning: inner", "");
        assert_eq!(legacy_tab.diagnostics.len(), 1);
        assert_eq!(legacy_tab.diagnostics[0].file, None);
        assert_eq!(legacy_tab.diagnostics[0].severity, "error");
        assert_eq!(
            legacy_tab.diagnostics[0].message,
            "see /src/M.lean:5:1: warning: inner"
        );

        let invalid_outer_nested =
            parse_lean_output("M.lean:5:x: error: see /src/M.lean:5:1: warning: inner", "");
        assert_eq!(invalid_outer_nested.diagnostics.len(), 1);
        let diagnostic = &invalid_outer_nested.diagnostics[0];
        assert_eq!(diagnostic.file, None);
        assert_eq!(diagnostic.line, None);
        assert_eq!(diagnostic.column, None);
        assert_eq!(diagnostic.severity, "error");
        assert_eq!(diagnostic.message, "see /src/M.lean:5:1: warning: inner");
    }

    #[test]
    fn bracket_overflow_coordinates_retain_baseline_malformed_behavior() {
        for line in [
            "[N.lean]:5:18446744073709551616: warning: see M.lean:5:1: warning: nested",
            "[N.lean]:18446744073709551616:1: info: see M.lean:5:1: info: nested",
            "[N.lean]:5:18446744073709551616: warning: normal",
        ] {
            let parsed = parse_lean_output(line, "");
            assert_eq!(parsed.diagnostics.len(), 0, "{line:?}");
            assert_eq!(parsed.error_count(), 1, "{line:?}");
            assert_eq!(parsed.malformed_count(), 1, "{line:?}");
        }

        let nested =
            parse_lean_output("[N.lean]:5:1: warning: see M.lean:5:1: warning: nested", "");
        assert_eq!(nested.diagnostics.len(), 1);
        let diagnostic = &nested.diagnostics[0];
        assert_eq!(diagnostic.file, None);
        assert_eq!(diagnostic.line, None);
        assert_eq!(diagnostic.column, None);
        assert_eq!(diagnostic.severity, "warning");
        assert_eq!(diagnostic.message, "see M.lean:5:1: warning: nested");
        assert_eq!(nested.malformed_count(), 0);
    }

    #[test]
    fn legacy_context_free_line_spans_fail_closed_for_u40() {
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

        // U38 source-identity rule: legacy context-free helpers carry no
        // module or digest identity, so physical-line-only fallback must fail
        // closed. This behavior change is recorded for U40 evidence.
        assert!(
            parsed.theorem_diagnostics(&theorem).is_empty(),
            "legacy helper cannot use physical spans without source identity"
        );
        assert!(
            !parsed.has_theorem_failure(&theorem),
            "legacy helper cannot infer failure from physical spans alone"
        );
        assert!(!parsed.has_theorem_failure(&other));
    }
    #[cfg(all(feature = "std", unix))]
    fn runner_fixture_root(name: &str) -> crate::fixture::OwnedFixtureDir {
        let base = std::env::temp_dir();
        let base = fs::canonicalize(&base).unwrap_or(base);
        let pid = std::process::id();
        crate::fixture::claim_unique("runner", |id| {
            let stem = format!("karpal-verify-runner-{name}-{pid}");
            base.join(crate::fixture::candidate_name(&stem, id))
        })
    }

    #[cfg(all(feature = "std", unix))]
    fn write_unix_executable(path: &Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        fs::write(path, format!("#!/bin/sh\n{body}\n")).expect("fixture should be written");
        let mut permissions = fs::metadata(path)
            .expect("fixture metadata should be readable")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).expect("fixture should be executable");
    }

    #[cfg(all(feature = "std", unix))]
    fn bound_smt_fixture(root: &Path, script_body: &str) -> (InvocationPlan, String, String) {
        let fixture = root.join("tool.sh");
        write_unix_executable(&fixture, script_body);
        let input = root.join("input.smt2");
        let bytes = b"original bytes\n";
        fs::write(&input, bytes).expect("input should be written");
        let digest = sha256_hex(bytes);
        let input_path = input.to_str().expect("input path UTF-8").to_string();
        let executable = fixture.to_str().expect("fixture path UTF-8").to_string();
        let binding = crate::PlanBinding::for_statement_with_roles(
            CommandKind::Smt,
            0,
            "statement".into(),
            vec![digest.clone()],
            None,
            None,
        );
        let plan = InvocationPlan {
            kind: CommandKind::Smt,
            executable,
            args: vec![input_path.clone()],
            working_directory: None,
            input_files: vec![input_path],
            obligation_id: Some(0),
            binding: Some(binding),
        };
        (plan, digest, fixture.to_string_lossy().into_owned())
    }

    #[cfg(unix)]
    struct FaultAfterSix {
        bytes: &'static [u8],
        pos: usize,
        error: &'static str,
    }

    #[cfg(unix)]
    impl FaultAfterSix {
        fn new(bytes: &'static [u8], error: &'static str) -> Self {
            assert_eq!(bytes.len(), 6, "fault reader yields exactly six bytes");
            Self {
                bytes,
                pos: 0,
                error,
            }
        }
    }

    #[cfg(unix)]
    impl Read for FaultAfterSix {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pos < self.bytes.len() {
                let count = (self.bytes.len() - self.pos).min(buf.len());
                buf[..count].copy_from_slice(&self.bytes[self.pos..self.pos + count]);
                self.pos += count;
                Ok(count)
            } else {
                Err(io::Error::other(self.error))
            }
        }
    }

    #[cfg(all(feature = "std", unix))]
    #[test]
    fn stream_capture_records_read_error_from_failing_reader() {
        let capture = StreamCapture::spawn(FaultAfterSix::new(b"unsat\n", "captured read failure"));
        let deadline = Instant::now() + Duration::from_secs(5);
        assert!(capture.wait(deadline), "capture thread should finish");
        assert_eq!(capture.bytes(), b"unsat\n");
        assert_eq!(
            capture.read_error().as_deref(),
            Some("captured read failure"),
            "read_error() itself must carry the real Err(error) message"
        );
        assert!(capture.incomplete());
    }

    #[cfg(unix)]
    #[test]
    fn failing_read_after_six_bytes_is_failure_observed_only_and_not_checking() {
        let obligation = Obligation::associativity(
            "law",
            crate::Origin::new("crate", "item"),
            crate::Sort::Int,
            "combine",
        );
        let root = runner_fixture_root("stdout-read-fault");
        let (plan, _digest, _tool) = bound_smt_fixture(&root, "printf 'unsat\\n'\nexit 0");
        let mut hooks = RunHooks {
            stdout_capture_override: Some(Box::new(FaultAfterSix::new(
                b"unsat\n",
                "stdout fixture read failure",
            ))),
            ..RunHooks::default()
        };
        let result = LocalProcessRunner::new().run_with_hooks(&plan, &mut hooks);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, Some(0));
        assert_eq!(result.stdout, "unsat\n");
        assert_eq!(
            result.stderr, "stdout read error: stdout fixture read failure\n",
            "unexpected stderr"
        );
        assert_eq!(result.authority(), ExecutionAuthority::ObservedOnly);
        assert!(!result.is_trusted_success());
        assert_eq!(
            result.certificate_for(0, &obligation),
            Err(crate::TrustError::NotChecking)
        );

        let stderr_root = runner_fixture_root("stderr-read-fault");
        let (stderr_plan, _digest, _tool) =
            bound_smt_fixture(&stderr_root, "printf 'unsat\\n'\nexit 0");
        let mut stderr_hooks = RunHooks {
            stderr_capture_override: Some(Box::new(FaultAfterSix::new(
                b"oops!!",
                "stderr fixture read failure",
            ))),
            ..RunHooks::default()
        };
        let stderr_result =
            LocalProcessRunner::new().run_with_hooks(&stderr_plan, &mut stderr_hooks);
        assert_eq!(stderr_result.status, ExecutionStatus::Failure);
        assert_eq!(stderr_result.exit_code, Some(0));
        assert_eq!(stderr_result.stdout, "unsat\n");
        assert_eq!(
            stderr_result.stderr, "oops!!\nstderr read error: stderr fixture read failure\n",
            "unexpected stderr"
        );
        assert_eq!(stderr_result.authority(), ExecutionAuthority::ObservedOnly);
        assert_eq!(
            stderr_result.certificate_for(0, &obligation),
            Err(crate::TrustError::NotChecking)
        );
    }

    #[cfg(unix)]
    #[test]
    fn final_decision_after_expiry_is_a_failure() {
        let root = runner_fixture_root("final-deadline");
        let script = "case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\nprintf 'unsat\\n'\nexit 0";
        let (plan, digest, _) = bound_smt_fixture(&root, script);
        let runner = LocalProcessRunner::new().with_deadline(Duration::from_secs(10));

        let mut before_hooks = RunHooks {
            after_classification: Some(Box::new(|deadline_at| {
                deadline_at.checked_sub(Duration::from_nanos(100))
            })),
            after_cache: Some(Box::new(|deadline_at| {
                deadline_at.checked_sub(Duration::from_nanos(1))
            })),
            ..RunHooks::default()
        };
        let before = runner.run_with_hooks(&plan, &mut before_hooks);
        crate::execution::assert_smt(
            &before,
            ExecutionStatus::Unsat,
            crate::execution::SMT_UNSAT,
            "final deadline before control",
        );
        assert_eq!(before.status, ExecutionStatus::Unsat);
        assert_eq!(before.stdout, "unsat\n");
        assert_eq!(before.stderr, "");
        assert_eq!(before.exit_code, Some(0));
        assert_eq!(
            before.artifact_digest_at_execution.as_deref(),
            Some(digest.as_str())
        );
        assert!(!before.output_truncated);
        assert!(before.is_trusted_success());
        assert!(before.smt_output.is_some());

        for offset in [0i64, 1i64] {
            let mut hooks = RunHooks {
                after_classification: Some(Box::new(|deadline_at| {
                    deadline_at.checked_sub(Duration::from_nanos(100))
                })),
                after_cache: Some(Box::new(move |deadline_at| {
                    if offset == 0 {
                        Some(deadline_at)
                    } else {
                        deadline_at.checked_add(Duration::from_nanos(1))
                    }
                })),
                ..RunHooks::default()
            };
            let result = runner.run_with_hooks(&plan, &mut hooks);
            assert_eq!(result.status, ExecutionStatus::Failure, "offset {offset}");
            assert_eq!(result.stdout, "unsat\n", "offset {offset}");
            assert_eq!(
                result.stderr, "deadline exceeded after 10s",
                "offset {offset}"
            );
            assert_eq!(result.exit_code, Some(0), "offset {offset}");
            assert_eq!(
                result.artifact_digest_at_execution.as_deref(),
                Some(digest.as_str()),
                "offset {offset}"
            );
            assert!(!result.output_truncated, "offset {offset}");
            assert!(!result.is_trusted_success(), "offset {offset}");
            assert!(result.smt_output.is_none(), "offset {offset}");
            assert!(result.lean_output.is_none(), "offset {offset}");
        }

        // Scheduling-gap assertion: the probe receives the exact original
        // deadline, and an early-only final check is distinguishable because
        // the controlled clock crosses expiry after classification.
        let originals = std::rc::Rc::new(std::cell::RefCell::new(None));
        let probes = std::rc::Rc::new(std::cell::RefCell::new(None));
        let original_slot = std::rc::Rc::clone(&originals);
        let probe_slot = std::rc::Rc::clone(&probes);
        let mut gap_hooks = RunHooks {
            on_original_deadline: Some(Box::new(move |deadline_at| {
                *original_slot.borrow_mut() = Some(deadline_at);
            })),
            on_probe_deadline: Some(Box::new(move |deadline_at| {
                *probe_slot.borrow_mut() = Some(deadline_at);
            })),
            before_probe: Some(Box::new(|| {
                std::thread::sleep(Duration::from_millis(5));
            })),
            ..RunHooks::default()
        };
        let gap_result = runner.run_with_hooks(&plan, &mut gap_hooks);
        assert_eq!(gap_result.status, ExecutionStatus::Unsat);
        assert_eq!(gap_result.stdout, "unsat\n");
        assert_eq!(gap_result.stderr, "");
        assert_eq!(gap_result.exit_code, Some(0));
        let original = originals.borrow().expect("original deadline recorded");
        let probe = probes.borrow().expect("probe deadline recorded");
        assert_eq!(
            original, probe,
            "the probe must receive the original deadline, not a reconstructed one"
        );

        // A post-substitution seam injects an inconsistent operand: the probe
        // still runs, but the execution validator refuses the checking spawn.
        let probe_marker = root.join("probe-marker");
        let check_marker = root.join("check-marker");
        let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/probe-marker\" || exit $?; printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/check-marker\" || exit $?\nprintf 'unsat\\n'\nexit 0";
        let (plan, _digest, _) = bound_smt_fixture(&root, script);
        let mut seam_hooks = RunHooks {
            after_substitution: Some(Box::new(|arguments| {
                let replacement = arguments[0].clone();
                arguments[0] = format!("{replacement}.other");
            })),
            ..RunHooks::default()
        };
        let seam = runner.run_with_hooks(&plan, &mut seam_hooks);
        assert_eq!(seam.status, ExecutionStatus::Failure);
        assert_eq!(seam.exit_code, None);
        assert_eq!(seam.stdout, "");
        assert_eq!(
            seam.stderr,
            "unsupported invocation: execution arguments do not match the admitted SMT production"
        );
        assert!(
            probe_marker.exists(),
            "the probe must have run before validation"
        );
        assert!(!check_marker.exists(), "the checking spawn must not run");

        // Real system-clock expiry with no forced clock value: sleep past the
        // actual deadline after cache construction so the production
        // `Instant::now() >= deadline_at` comparison is exercised.
        let real_runner = LocalProcessRunner::new().with_deadline(Duration::from_secs(1));
        let mut real_hooks = RunHooks {
            after_cache: Some(Box::new(|deadline_at| {
                let until = deadline_at.saturating_duration_since(Instant::now())
                    + Duration::from_millis(5);
                std::thread::sleep(until);
                None
            })),
            ..RunHooks::default()
        };
        let real = real_runner.run_with_hooks(&plan, &mut real_hooks);
        assert!(
            real_hooks.forced_final_now.is_none(),
            "real-clock case must not inject a forced clock value"
        );
        assert_eq!(real.status, ExecutionStatus::Failure);
        assert_eq!(real.stdout, "unsat\n");
        assert_eq!(real.stderr, "deadline exceeded after 1s");
        assert_eq!(real.exit_code, Some(0));
        assert_eq!(
            real.artifact_digest_at_execution.as_deref(),
            Some(digest.as_str())
        );
        assert!(!real.output_truncated);
        assert!(!real.is_trusted_success());
        assert!(real.smt_output.is_none());
        assert!(real.lean_output.is_none());
    }

    #[cfg(all(feature = "std", unix))]
    #[test]
    fn lean_final_deadline_check_is_authoritative_before_at_after_expiry() {
        let root = runner_fixture_root("lean-final-deadline");
        let script = "case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\nprintf '%s\\n' '{\"severity\":\"info\",\"message\":\"ok\"}'\nexit 0";
        let (plan, _sources) = bound_lake_fixture(&root, script);
        let runner = LocalProcessRunner::new().with_deadline(Duration::from_secs(10));

        let mut before_hooks = RunHooks {
            after_classification: Some(Box::new(|deadline_at| {
                deadline_at.checked_sub(Duration::from_nanos(100))
            })),
            after_cache: Some(Box::new(|deadline_at| {
                deadline_at.checked_sub(Duration::from_nanos(1))
            })),
            ..RunHooks::default()
        };
        let before = runner.run_with_hooks(&plan, &mut before_hooks);
        crate::execution::assert_lean(
            &before,
            "{\"severity\":\"info\",\"message\":\"ok\"}\n",
            "",
            "lean final deadline before control",
        );
        assert_eq!(before.status, ExecutionStatus::Success);
        assert_eq!(
            before.stdout,
            "{\"severity\":\"info\",\"message\":\"ok\"}\n"
        );
        assert_eq!(before.exit_code, Some(0));
        assert!(before.lean_output.is_some());
        assert!(before.is_trusted_success());

        for offset in [0i64, 1i64] {
            let mut hooks = RunHooks {
                after_classification: Some(Box::new(|deadline_at| {
                    deadline_at.checked_sub(Duration::from_nanos(100))
                })),
                after_cache: Some(Box::new(move |deadline_at| {
                    if offset == 0 {
                        Some(deadline_at)
                    } else {
                        deadline_at.checked_add(Duration::from_nanos(1))
                    }
                })),
                ..RunHooks::default()
            };
            let result = runner.run_with_hooks(&plan, &mut hooks);
            assert_eq!(result.status, ExecutionStatus::Failure, "offset {offset}");
            assert_eq!(
                result.stdout, "{\"severity\":\"info\",\"message\":\"ok\"}\n",
                "offset {offset}"
            );
            assert_eq!(
                result.stderr, "deadline exceeded after 10s",
                "offset {offset}"
            );
            assert_eq!(result.exit_code, Some(0), "offset {offset}");
            assert!(!result.is_trusted_success(), "offset {offset}");
            assert!(result.lean_output.is_none(), "offset {offset}");
            assert!(result.smt_output.is_none(), "offset {offset}");
        }
    }

    #[test]
    fn finished_pipe_after_exit_check() {
        let capture = StreamCapture::spawn(io::empty());
        let future = Instant::now() + Duration::from_secs(5);
        assert!(capture.wait(future), "finished stream within budget");
        let crossed = Instant::now();
        assert!(
            !capture.wait(crossed),
            "a finished stream past the deadline must report expiry"
        );
    }

    #[cfg(all(feature = "std", unix))]
    fn bound_lake_fixture(root: &Path, script_body: &str) -> (InvocationPlan, Vec<Vec<u8>>) {
        let fixture = root.join("lake-tool.sh");
        write_unix_executable(&fixture, script_body);
        let module_path = root.join("lean").join("K.lean");
        let lakefile_path = root.join("lakefile.lean");
        let toolchain_path = root.join("lean-toolchain");
        fs::create_dir_all(root.join("lean")).expect("lean dir");
        let module_bytes = b"module K\n".to_vec();
        let lakefile_bytes = b"lean_lib K\n".to_vec();
        let toolchain_bytes = b"leanprover/lean4:stable\n".to_vec();
        fs::write(&module_path, &module_bytes).expect("module");
        fs::write(&lakefile_path, &lakefile_bytes).expect("lakefile");
        fs::write(&toolchain_path, &toolchain_bytes).expect("toolchain");
        let digests = vec![
            sha256_hex(&module_bytes),
            sha256_hex(&lakefile_bytes),
            sha256_hex(&toolchain_bytes),
        ];
        let binding = crate::PlanBinding::for_module_with_driver(
            digests,
            Vec::new(),
            crate::LeanDriver::LakeEnv,
        );
        let plan = InvocationPlan {
            kind: CommandKind::Lean,
            executable: fixture.to_string_lossy().into_owned(),
            args: vec!["env".into(), "lean".into(), "lean/K.lean".into()],
            working_directory: Some(root.to_string_lossy().into_owned()),
            input_files: vec![
                module_path.to_string_lossy().into_owned(),
                lakefile_path.to_string_lossy().into_owned(),
                toolchain_path.to_string_lossy().into_owned(),
            ],
            obligation_id: None,
            binding: Some(binding),
        };
        (plan, vec![module_bytes, lakefile_bytes, toolchain_bytes])
    }

    #[cfg(unix)]
    #[test]
    fn controlled_staging_failure_cleans_owned_paths() {
        let root = runner_fixture_root("controlled-cleanup");
        let temp = root.join("tmp");
        fs::create_dir_all(&temp).expect("tmp");
        let non_owned = temp.join("keep");
        fs::write(&non_owned, b"keep").expect("non-owned");
        let assert_only_non_owned = |label: &str| {
            let entries = fs::read_dir(&temp)
                .expect("tmp readable")
                .map(|entry| entry.expect("entry").file_name())
                .filter(|name| name != "keep")
                .collect::<Vec<_>>();
            assert!(entries.is_empty(), "{label} left owned paths: {entries:?}");
            assert_eq!(fs::read(&non_owned).expect("non-owned kept"), b"keep");
        };
        let runner = LocalProcessRunner::new().with_deadline(Duration::from_secs(5));
        let fixture_script =
            "case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\nexit 0";
        let (lake_plan, lake_sources) = bound_lake_fixture(&root, fixture_script);

        let mut stage_write_hooks = RunHooks {
            fail_stage_write: true,
            temp_directory: Some(temp.clone()),
            ..RunHooks::default()
        };
        let result = runner.run_with_hooks(&lake_plan, &mut stage_write_hooks);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(result.stderr, "controlled staging write failure");
        assert_only_non_owned("stage write failure");
        for (path, original) in lake_plan.input_files.iter().zip(&lake_sources) {
            assert_eq!(&fs::read(path).expect("source preserved"), original);
        }

        let mut stage_root_hooks = RunHooks {
            fail_stage_root: true,
            temp_directory: Some(temp.clone()),
            ..RunHooks::default()
        };
        let result = runner.run_with_hooks(&lake_plan, &mut stage_root_hooks);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_only_non_owned("stage root failure");

        let (smt_plan, _digest, _) = bound_smt_fixture(
            &root,
            "case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\nprintf 'unsat\\n'\nexit 0",
        );
        let mut snapshot_write_hooks = RunHooks {
            fail_snapshot_write: true,
            temp_directory: Some(temp.clone()),
            ..RunHooks::default()
        };
        let result = runner.run_with_hooks(&smt_plan, &mut snapshot_write_hooks);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(result.stderr, "controlled snapshot write failure");
        assert_only_non_owned("snapshot write failure");

        let mut probe_root_hooks = RunHooks {
            fail_probe_root: true,
            temp_directory: Some(temp.clone()),
            ..RunHooks::default()
        };
        let result = runner.run_with_hooks(&smt_plan, &mut probe_root_hooks);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(result.stderr, "controlled staging root failure");
        assert_only_non_owned("probe root failure");
    }

    #[test]
    fn execution_validator_requires_specific_lake_module() {
        let root = crate::fixture::claim_unique("runner-validator", |id| {
            std::env::temp_dir().join(format!(
                "karpal-verify-runner-validator-{}-{id}",
                std::process::id()
            ))
        });
        let check_root = root.join("specific-check");
        let staged = check_root.join("lean").join("K.lean");
        let shape = BoundShape::LakeEnv {
            lean_executable: "lean".into(),
            relative_module: "lean/K.lean".into(),
        };
        let arguments = vec!["env".into(), "lean".into(), "lean/K.lean".into()];
        assert_eq!(
            validate_execution_arguments(
                &shape,
                &arguments,
                None,
                Some(&check_root),
                Some(&staged)
            ),
            Ok(())
        );
        let other_module = root.join("other-check").join("lean").join("K.lean");
        assert!(
            validate_execution_arguments(
                &shape,
                &arguments,
                None,
                Some(&check_root),
                Some(&other_module)
            )
            .is_err()
        );
        let mut non_exact = arguments.clone();
        non_exact[2] = "./lean/K.lean".into();
        assert!(
            validate_execution_arguments(
                &shape,
                &non_exact,
                None,
                Some(&check_root),
                Some(&staged)
            )
            .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn lean_binding_without_driver_is_refused_before_probe() {
        let root = runner_fixture_root("binding-driver");
        let probe_marker = root.join("probe");
        let fixture = root.join("tool.sh");
        let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/probe\" || exit $?\nexit 0";
        write_unix_executable(&fixture, script);
        let input = root.join("K.lean");
        fs::write(&input, b"module K\n").expect("input");
        let digest = sha256_hex(b"module K\n");
        let binding = crate::PlanBinding::for_module(vec![digest], Vec::new());
        let plan = InvocationPlan {
            kind: CommandKind::Lean,
            executable: fixture.to_string_lossy().into_owned(),
            args: vec![input.to_string_lossy().into_owned()],
            working_directory: Some(root.to_string_lossy().into_owned()),
            input_files: vec![input.to_string_lossy().into_owned()],
            obligation_id: None,
            binding: Some(binding),
        };
        let result = LocalProcessRunner::new().run(&plan);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert!(
            result.stderr.starts_with("unsupported invocation:"),
            "unexpected stderr: {}",
            result.stderr
        );
        assert!(!probe_marker.exists());
    }
    #[cfg(unix)]
    #[test]
    fn real_non_owned_collisions_are_preserved() {
        let root = runner_fixture_root("real-collision");
        let temp = root.join("tmp");
        fs::create_dir_all(&temp).expect("tmp");
        let collision_dir = temp.join("collision");
        fs::create_dir_all(&collision_dir).expect("collision dir");
        fs::write(collision_dir.join("inner"), b"owned by no run").expect("collision inner");
        let collision_file = temp.join("collision.smt2");
        fs::write(&collision_file, b"preexisting snapshot").expect("collision file");
        let (plan, digest, _) = bound_smt_fixture(
            &root,
            "case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\nprintf 'unsat\\n'\nexit 0",
        );
        let mut hooks = RunHooks {
            temp_directory: Some(temp.clone()),
            forced_stem: Some("collision".into()),
            ..RunHooks::default()
        };
        let result = LocalProcessRunner::new()
            .with_deadline(Duration::from_secs(5))
            .run_with_hooks(&plan, &mut hooks);
        crate::execution::assert_smt(
            &result,
            ExecutionStatus::Unsat,
            crate::execution::SMT_UNSAT,
            "real non-owned collision control",
        );
        crate::execution::assert_trusted_success(&result, "real non-owned collision control");
        assert_eq!(
            result.status,
            ExecutionStatus::Unsat,
            "stderr: {}",
            result.stderr
        );
        assert_eq!(
            result.artifact_digest_at_execution.as_deref(),
            Some(digest.as_str())
        );
        assert_eq!(
            fs::read(collision_dir.join("inner")).expect("collision inner preserved"),
            b"owned by no run"
        );
        assert_eq!(
            fs::read(&collision_file).expect("collision file preserved"),
            b"preexisting snapshot"
        );
        let entries = fs::read_dir(&temp)
            .expect("tmp readable")
            .map(|entry| entry.expect("entry").file_name())
            .collect::<Vec<_>>();
        assert_eq!(
            entries.len(),
            2,
            "owned suffixed paths must be cleaned: {entries:?}"
        );
        assert_eq!(
            fs::read(&plan.input_files[0]).expect("source preserved"),
            b"original bytes\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn bound_lake_env_post_substitution_refusal_cleans_owned_tree() {
        let root = runner_fixture_root("lake-env-seam");
        let temp = root.join("tmp");
        fs::create_dir_all(&temp).expect("tmp");
        let probe_marker = root.join("probe-marker");
        let check_marker = root.join("check-marker");
        let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/probe-marker\" || exit $?; printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/check-marker\" || exit $?\nexit 0";
        let (plan, lake_sources) = bound_lake_fixture(&root, script);
        let mut hooks = RunHooks {
            temp_directory: Some(temp.clone()),
            after_substitution: Some(Box::new(|arguments| {
                arguments[2] = format!("{}.other", arguments[2]);
            })),
            ..RunHooks::default()
        };
        let result = LocalProcessRunner::new()
            .with_deadline(Duration::from_secs(5))
            .run_with_hooks(&plan, &mut hooks);
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert_eq!(result.exit_code, None);
        assert_eq!(result.stdout, "");
        assert_eq!(
            result.stderr,
            "unsupported invocation: execution arguments do not match the admitted LakeEnv production"
        );
        assert!(probe_marker.exists(), "probe must have run");
        assert!(!check_marker.exists(), "checker must not have run");
        assert_eq!(
            fs::read_dir(&temp).expect("temp readable").count(),
            0,
            "owned stage/check/probe trees must be cleaned"
        );
        for (path, original) in plan.input_files.iter().zip(&lake_sources) {
            assert_eq!(&fs::read(path).expect("lake source preserved"), original);
        }
    }

    #[cfg(unix)]
    #[test]
    fn kani_and_direct_substitution_seams_report_exact_errors() {
        let root = runner_fixture_root("kani-direct-seam");
        // Kani bound plan with a fixture executable.
        let kani_fixture = root.join("kani-tool.sh");
        let kani_probe = root.join("kani-probe");
        let kani_check = root.join("kani-check");
        write_unix_executable(
            &kani_fixture,
            "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/kani-probe\" || exit $?; printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/kani-check\" || exit $?; printf 'VERIFICATION:- SUCCESSFUL\\n'; exit 0",
        );
        let kani_input = root.join("harness.rs");
        fs::write(&kani_input, b"fn harness() {}\n").expect("kani input");
        let kani_digest = sha256_hex(b"fn harness() {}\n");
        let kani_plan = InvocationPlan {
            kind: CommandKind::Kani,
            executable: kani_fixture.to_string_lossy().into_owned(),
            args: vec![
                "--harness".into(),
                "harness_sel".into(),
                kani_input.to_string_lossy().into_owned(),
            ],
            working_directory: None,
            input_files: vec![kani_input.to_string_lossy().into_owned()],
            obligation_id: Some(0),
            binding: Some(crate::PlanBinding::for_statement_with_roles(
                CommandKind::Kani,
                0,
                "statement".into(),
                vec![kani_digest],
                None,
                Some("harness_sel".into()),
            )),
        };
        let mut kani_hooks = RunHooks {
            after_substitution: Some(Box::new(|arguments| {
                arguments[2] = format!("{}.other", arguments[2]);
            })),
            ..RunHooks::default()
        };
        let kani_result = LocalProcessRunner::new()
            .with_deadline(Duration::from_secs(5))
            .run_with_hooks(&kani_plan, &mut kani_hooks);
        assert_eq!(kani_result.status, ExecutionStatus::Failure);
        assert_eq!(kani_result.exit_code, None);
        assert_eq!(kani_result.stdout, "");
        assert_eq!(
            kani_result.stderr,
            "unsupported invocation: execution arguments do not match the admitted Kani production"
        );
        assert!(kani_probe.exists());
        assert!(!kani_check.exists());

        // Direct Lean bound plan with a fixture executable.
        let direct_fixture = root.join("direct-tool.sh");
        let direct_probe = root.join("direct-probe");
        let direct_check = root.join("direct-check");
        write_unix_executable(
            &direct_fixture,
            "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) touch \"$root/direct-probe\" || exit $?; printf 'fixture 1\\n'; exit 0;; esac\ntouch \"$root/direct-check\" || exit $?; printf 'unsat\\n'; exit 0",
        );
        let direct_input = root.join("K.lean");
        fs::write(&direct_input, b"module K\n").expect("direct input");
        let direct_digest = sha256_hex(b"module K\n");
        let direct_plan = InvocationPlan {
            kind: CommandKind::Lean,
            executable: direct_fixture.to_string_lossy().into_owned(),
            args: vec![direct_input.to_string_lossy().into_owned()],
            working_directory: None,
            input_files: vec![direct_input.to_string_lossy().into_owned()],
            obligation_id: Some(0),
            binding: Some(crate::PlanBinding::for_module_with_driver(
                vec![direct_digest],
                Vec::new(),
                crate::LeanDriver::Direct,
            )),
        };
        let mut direct_hooks = RunHooks {
            after_substitution: Some(Box::new(|arguments| {
                arguments[0] = format!("{}.other", arguments[0]);
            })),
            ..RunHooks::default()
        };
        let direct_result = LocalProcessRunner::new()
            .with_deadline(Duration::from_secs(5))
            .run_with_hooks(&direct_plan, &mut direct_hooks);
        assert_eq!(direct_result.status, ExecutionStatus::Failure);
        assert_eq!(direct_result.exit_code, None);
        assert_eq!(direct_result.stdout, "");
        assert_eq!(
            direct_result.stderr,
            "unsupported invocation: execution arguments do not match the admitted Lean Direct production"
        );
        assert!(direct_probe.exists());
        assert!(!direct_check.exists());
    }

    #[test]
    fn private_receipt_rejection_and_requested_plan_helpers_preserve_observation() {
        let plan = sample_plan(CommandKind::Smt);
        let fields = ExecutionResultFields {
            plan: plan.clone(),
            status: ExecutionStatus::Unsat,
            stdout: "unsat".into(),
            stderr: String::new(),
            exit_code: Some(0),
            backend_version: None,
            smt_output: Some(parse_smt_output("unsat", "")),
            lean_output: None,
            artifact_digest_at_execution: None,
            output_truncated: false,
        };
        let safe = ExecutionResult::from_fields(fields.clone());
        assert!(!safe.is_observed());
        assert!(!safe.observation_matches());
        assert_eq!(safe.authority(), ExecutionAuthority::ObservedOnly);
        assert_eq!(safe.rejection_reason(), None);

        // SAFETY: these fields are the fixture's exact observed decision and
        // the authority is explicitly downgraded to `ObservedOnly`.
        let observed = unsafe {
            ExecutionResult::from_observed_fields(fields.clone(), ExecutionAuthority::ObservedOnly)
        };
        assert!(observed.is_observed());
        assert!(observed.observation_matches());
        assert_eq!(observed.rejection_reason(), None);
        let accepted = observed.clone().for_requested_plan(&plan);
        assert_eq!(accepted.rejection_reason(), None);

        let mut edited = observed.clone();
        edited.stdout = "sat".into();
        assert!(!edited.observation_matches());
        let changed = edited.clone().for_requested_plan(&plan);
        assert_eq!(changed.rejection_reason(), None);
        assert!(!changed.observation_matches());

        let mut wrong_plan = plan.clone();
        wrong_plan.args.push("--foreign".into());
        let wrong_fields = ExecutionResultFields {
            plan: wrong_plan,
            ..fields
        };
        // SAFETY: these fields are the fixture's exact observed foreign plan
        // and the authority is explicitly `ObservedOnly`.
        let foreign = unsafe {
            ExecutionResult::from_observed_fields(wrong_fields, ExecutionAuthority::ObservedOnly)
        };
        assert_eq!(foreign.rejection_reason(), None);
        let rejected = foreign.for_requested_plan(&plan);
        assert_eq!(rejected.rejection_reason(), Some("foreign plan"));
        assert!(rejected.observation_matches());
        let first = rejected.with_rejection(ExecutionRejection::WrongSubject("statement".into()));
        assert_eq!(first.rejection_reason(), Some("foreign plan"));
    }

    #[test]
    fn decode_lean_reader_json_requires_complete_diagnostic_before_policy() {
        for record in [
            r#"{"severity":"warning","data":"sorry"}"#,
            r#"{"message":"error: failed","data":"sorry"}"#,
            r#"{"severity":"bogus","message":"error: failed","data":"sorry"}"#,
            r#"{"severity":"warning","message":false,"data":"sorry"}"#,
            r#"{"severity":false,"message":"error: failed","data":"sorry"}"#,
        ] {
            assert_eq!(
                decode_lean_reader_json(record),
                Err(JsonRecordError::NotDiagnostic),
                "record {record:?}"
            );
        }
        let (severity, message, policy) =
            decode_lean_reader_json(r#"{"severity":"info","message":"ok","data":"benign"}"#)
                .expect("valid diagnostic record");
        assert_eq!(severity, "info");
        assert_eq!(message, "ok");
        assert!(!policy.admission);
        assert!(!policy.error_marker);
    }

    #[test]
    fn direct_lean_identity_validator_rejects_malformed_and_unreachable_bindings() {
        let obligation = Obligation::associativity(
            "sum_assoc",
            crate::Origin::new("karpal-core", "Semigroup for i32"),
            crate::Sort::Int,
            "combine",
        );
        let statement = obligation_digest(&obligation);
        let module_digest = sha256_hex(b"module M\n");

        let positional_plan = InvocationPlan {
            kind: CommandKind::Lean,
            executable: "tool".into(),
            args: vec!["M.lean".into()],
            working_directory: None,
            input_files: vec!["M.lean".into()],
            obligation_id: None,
            binding: Some(crate::PlanBinding::for_statement_with_roles(
                CommandKind::Lean,
                0,
                statement.clone(),
                vec![module_digest.clone()],
                Some(crate::LeanDriver::Direct),
                None,
            )),
        };
        let positional_binding = positional_plan.binding.as_ref().expect("binding");
        let positional_error = validate_direct_identity(&positional_plan, positional_binding, 0)
            .expect_err("Lean binding position Some must be refused");
        assert!(
            matches!(
                &positional_error,
                TrustError::Mismatch { expected, .. }
                    if expected.to_ascii_lowercase().contains("position")
            ),
            "unexpected positional error: {positional_error:?}"
        );

        let moduleless_plan = InvocationPlan {
            kind: CommandKind::Lean,
            executable: "tool".into(),
            args: vec!["M.lean".into()],
            working_directory: None,
            input_files: vec!["M.lean".into()],
            obligation_id: None,
            binding: Some(crate::PlanBinding::for_module_with_driver(
                vec![module_digest.clone()],
                vec![statement.clone()],
                crate::LeanDriver::Direct,
            )),
        };
        let moduleless_binding = moduleless_plan.binding.as_ref().expect("binding");
        let moduleless_error = validate_direct_identity(&moduleless_plan, moduleless_binding, 0)
            .expect_err("Lean binding module None must be refused");
        match &moduleless_error {
            TrustError::Mismatch { expected, found } => {
                assert!(expected.contains("module name"), "{expected:?}");
                let found = found.as_deref().expect("found detail");
                assert!(found.contains("module name"), "{found:?}");
                assert!(found.contains("M.lean"), "{found:?}");
                assert_ne!(expected, found);
            }
            other => panic!("unexpected moduleless error: {other:?}"),
        }

        let lake_plan = InvocationPlan {
            kind: CommandKind::Lean,
            executable: "tool".into(),
            args: vec!["env".into(), "lean".into(), "lean/M.lean".into()],
            working_directory: Some("/project".into()),
            input_files: vec![
                "/project/lean/M.lean".into(),
                "/project/lakefile.lean".into(),
                "/project/lean-toolchain".into(),
            ],
            obligation_id: None,
            binding: Some(crate::PlanBinding::for_module_with_identity(
                vec![
                    module_digest.clone(),
                    sha256_hex(b"lakefile"),
                    sha256_hex(b"lean-toolchain"),
                ],
                vec![statement],
                crate::LeanDriver::LakeEnv,
                "M".into(),
            )),
        };
        let lake_binding = lake_plan.binding.as_ref().expect("binding");
        assert_eq!(
            validate_direct_identity(&lake_plan, lake_binding, 0),
            Ok(())
        );

        let mut wrong_relative = lake_plan.clone();
        wrong_relative.args[2] = "lean/Other.lean".into();
        let wrong_relative_binding = wrong_relative.binding.as_ref().expect("binding");
        match validate_direct_identity(&wrong_relative, wrong_relative_binding, 0) {
            Err(TrustError::Mismatch { expected, found }) => {
                assert!(expected.contains("module name"), "{expected:?}");
                assert!(expected.contains('M'), "{expected:?}");
                let found = found.as_deref().expect("found detail");
                assert!(found.contains("module name"), "{found:?}");
                assert!(found.contains("/project/lean/M.lean"), "{found:?}");
                assert!(found.contains("lean/Other.lean"), "{found:?}");
                assert_ne!(expected, found);
            }
            other => panic!("unexpected LakeEnv relative error: {other:?}"),
        }

        let mut wrong_inputs = lake_plan.clone();
        wrong_inputs.input_files.swap(1, 2);
        let wrong_inputs_binding = wrong_inputs.binding.as_ref().expect("binding");
        match validate_direct_identity(&wrong_inputs, wrong_inputs_binding, 0) {
            Err(TrustError::Mismatch { expected, found }) => {
                assert!(expected == "module name M", "{expected:?}");
                let found = found.as_deref().expect("found detail");
                assert!(found.contains("/project/lean-toolchain"), "{found:?}");
                assert!(found.contains("lean/M.lean"), "{found:?}");
                assert_ne!(expected, found);
            }
            other => panic!("unexpected LakeEnv input-order error: {other:?}"),
        }
    }
}
