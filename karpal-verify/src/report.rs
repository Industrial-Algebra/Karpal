// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::{
    ArtifactBatch, ArtifactKind, ArtifactRecord, Certificate, CommandKind, DryRunner,
    ExecutionResult, ExecutionStatus, LeanOutput, LeanTheorem, Obligation, ObligationBundle,
    VerifierRunner,
    hash::sha256_hex,
    runner::{DiagnosticSource, ExecutionAuthority, ExecutionRejection, ExecutionResultFields},
};
use core::cell::OnceCell;

#[cfg(feature = "std")]
use std::fmt::Write as _;

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{string::String, vec::Vec};

/// Schema version for serialized verification report JSON.
pub const VERIFICATION_REPORT_SCHEMA_VERSION: &str = "1";

/// One failed backend slot or refusal recorded in report order. Preflight and
/// module-global refusals live here alongside execution-derived failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendFailure {
    pub backend: &'static str,
    pub obligation_id: Option<usize>,
    pub name: String,
    pub reason: String,
}

/// Why an execution result does or does not count for the row it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotCheck {
    /// No plan of this kind for this row: unrun.
    Absent,
    /// Executed by a dry runner: unrun.
    DryRun,
    /// Kind, position, statement or artifact mismatch: a failure of this row.
    WrongSlot(String),
    /// A plan without an export-derived binding: a failure of this row.
    Unbound,
    /// Status Failure after the subject checks: a failure.
    Failed,
    /// Ran with the right subject, transcript not trusted: a failure.
    Untrusted,
    /// The only evidence that counts.
    Certified(Certificate),
}

/// Exact per-row outcome in the shared report algebra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowOutcome {
    Certified,
    Failed,
    DryRun,
    Unrun,
}

impl RowOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Certified => "certified",
            Self::Failed => "failed",
            Self::DryRun => "dryrun",
            Self::Unrun => "unrun",
        }
    }

    fn is_executed(self) -> bool {
        matches!(self, Self::Certified | Self::Failed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeanOrigin {
    None,
    ResultShared,
    RowStatement,
    ModuleIdentity,
    ModuleStatementGlobal,
    ModuleGlobal,
    StoredRefusal,
    BareMetadata,
    MetadataStatement,
    PlanRefusal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FailureOrigin {
    RowSmt(usize),
    RowKani(usize),
    RowLean(usize, LeanOrigin),
    Additional(usize),
    Module(LeanOrigin),
}

fn failure_reason(check: &SlotCheck) -> Option<String> {
    match check {
        SlotCheck::WrongSlot(reason) => Some(reason.clone()),
        SlotCheck::Unbound => Some("unbound".into()),
        SlotCheck::Failed => Some("failed".into()),
        SlotCheck::Untrusted => Some("untrusted".into()),
        SlotCheck::Absent | SlotCheck::DryRun | SlotCheck::Certified(_) => None,
    }
}

fn is_failed_check(check: &SlotCheck) -> bool {
    matches!(
        check,
        SlotCheck::WrongSlot(_) | SlotCheck::Unbound | SlotCheck::Failed | SlotCheck::Untrusted
    )
}

fn metadata_subject_check(certificate: &Certificate, row: &ObligationReport) -> Result<(), String> {
    let digest = row
        .obligation
        .digest()
        .map_err(|error| format!("invalid: {error}"))?;
    if certificate.obligation_digest.as_deref() != Some(digest.as_str()) {
        return Err("statement".into());
    }
    if certificate.obligation != row.obligation.summary() {
        return Err("statement".into());
    }
    Ok(())
}

fn dry_metadata_matches(
    module: &ModuleReport,
    result: &ExecutionResult,
    position: usize,
    certificate: &Certificate,
    theorem: Option<&LeanTheorem>,
) -> bool {
    if certificate.backend != <crate::LeanCertificate as crate::VerificationBackend>::NAME {
        return false;
    }
    let expected_witness = format!(
        "{}:{}:{}",
        result.plan.executable,
        crate::VerificationPolicy::for_kind(CommandKind::Lean).witness_suffix,
        position
    );
    let Some(theorem) = theorem else {
        return false;
    };
    let witness_ok = certificate.witness_ref == expected_witness
        || certificate.witness_ref == theorem.witness_ref(&module.module_name)
        || certificate.witness_ref
            == crate::LeanCertificate::witness_ref(&module.module_name, &theorem.theorem_name);
    if !witness_ok {
        return false;
    }
    let expected_artifact = module
        .artifact_path
        .as_deref()
        .or_else(|| result.plan.input_files.first().map(String::as_str));
    match (certificate.artifact_path.as_deref(), expected_artifact) {
        (Some(actual), Some(expected)) => actual == expected,
        (Some(_), None) => false,
        (None, _) => true,
    }
}

fn check_outcome(check: &SlotCheck, result: Option<&ExecutionResult>) -> &'static str {
    if failure_reason(check).is_some() {
        "failed"
    } else if matches!(check, SlotCheck::Certified(_)) {
        "certified"
    } else if matches!(check, SlotCheck::DryRun) {
        "dryrun"
    } else if result.is_some_and(|result| result.status == ExecutionStatus::Failure) {
        "failed"
    } else {
        "unrun"
    }
}

enum CheckingEvidence {
    DryRun,
    Proceed,
    WrongSlot(String),
    Unbound,
}

/// Shared receipt/authority/rejection gate for every execution-derived
/// certificate and for `unrun`.
fn checking_evidence_status(result: &ExecutionResult) -> CheckingEvidence {
    if let Some(reason) = result.rejection_reason() {
        return CheckingEvidence::WrongSlot(reason.to_string());
    }
    if result.is_observed() && !result.observation_matches() {
        return CheckingEvidence::WrongSlot("execution changed".into());
    }
    match (
        result.is_observed(),
        result.status == ExecutionStatus::DryRun,
    ) {
        (true, true) => return CheckingEvidence::WrongSlot("status".into()),
        (false, true) => return CheckingEvidence::DryRun,
        (false, false) => return CheckingEvidence::WrongSlot("unobserved".into()),
        (true, false) => {}
    }
    if result.plan.binding.is_none() {
        return CheckingEvidence::Unbound;
    }
    if result.authority() != ExecutionAuthority::CheckingInvocation {
        return CheckingEvidence::WrongSlot("not checking".into());
    }
    CheckingEvidence::Proceed
}

/// Decide whether an execution result counts for the given row slot, in the
/// shared receipt/authority/rejection order:
/// absent; private rejection reason; observed receipt mismatch
/// (`execution changed`); observed `DryRun` (`status`); unobserved `DryRun`;
/// unobserved non-dry (`unobserved`); missing binding (`unbound`); observed
/// non-checking authority (`not checking`); kind; position; statement;
/// artifact; validity; transcript/status trust.
pub fn check_slot(
    result: Option<&ExecutionResult>,
    kind: CommandKind,
    position: Option<usize>,
    obligation: &Obligation,
) -> SlotCheck {
    let Some(result) = result else {
        return SlotCheck::Absent;
    };
    match checking_evidence_status(result) {
        CheckingEvidence::DryRun => return SlotCheck::DryRun,
        CheckingEvidence::Proceed => {}
        CheckingEvidence::WrongSlot(reason) => return SlotCheck::WrongSlot(reason),
        CheckingEvidence::Unbound => return SlotCheck::Unbound,
    }
    if result.plan.kind != kind {
        return SlotCheck::WrongSlot("kind".into());
    }
    let Some(binding) = &result.plan.binding else {
        return SlotCheck::Unbound;
    };
    if binding.backend() != kind {
        return SlotCheck::WrongSlot("kind".into());
    }
    let row = match kind {
        CommandKind::Smt | CommandKind::Kani => {
            if binding.position() != position {
                return SlotCheck::WrongSlot("position".into());
            }
            let Some(row) = position else {
                return SlotCheck::WrongSlot("position".into());
            };
            if result.plan.obligation_id != Some(row) {
                return SlotCheck::WrongSlot("position".into());
            }
            row
        }
        CommandKind::Lean => {
            if binding.position().is_some() {
                return SlotCheck::WrongSlot("position".into());
            }
            if result.plan.obligation_id.is_some() {
                return SlotCheck::WrongSlot("position".into());
            }
            let Some(row) = position else {
                return SlotCheck::WrongSlot("position".into());
            };
            if let Err(reason) = validate_module_binding(result, None, None, None, None) {
                return SlotCheck::WrongSlot(reason);
            }
            row
        }
    };
    match result.certificate_for(row, obligation) {
        Err(crate::TrustError::Mismatch { .. }) => SlotCheck::WrongSlot("statement".into()),
        Err(crate::TrustError::ArtifactMismatch { .. }) => SlotCheck::WrongSlot("artifact".into()),
        Err(crate::TrustError::Invalid(error)) => SlotCheck::WrongSlot(format!("invalid: {error}")),
        Err(crate::TrustError::Unbound) => SlotCheck::Unbound,
        Err(crate::TrustError::Rejected { reason }) => SlotCheck::WrongSlot(reason),
        Err(crate::TrustError::Unobserved) => SlotCheck::WrongSlot("unobserved".into()),
        Err(crate::TrustError::ExecutionChanged) => {
            SlotCheck::WrongSlot("execution changed".into())
        }
        Err(crate::TrustError::NotChecking) => SlotCheck::WrongSlot("not checking".into()),
        Ok(certificate) => {
            if result.status == ExecutionStatus::Failure {
                return SlotCheck::Failed;
            }
            if !result.is_trusted_success() {
                return SlotCheck::Untrusted;
            }
            match certificate {
                Some(certificate) => SlotCheck::Certified(certificate),
                None => SlotCheck::Untrusted,
            }
        }
    }
}

fn module_file_matches(path: &str, module_name: &str) -> bool {
    let path = std::path::Path::new(path);
    path.extension().and_then(|ext| ext.to_str()) == Some("lean")
        && path.file_stem().and_then(|stem| stem.to_str()) == Some(module_name)
}

fn path_has_cur_or_parent(path: &std::path::Path) -> bool {
    path.components().any(|component| {
        matches!(
            component,
            std::path::Component::CurDir | std::path::Component::ParentDir
        )
    })
}

fn normalize_report_path(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut normalized = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => return None,
            std::path::Component::RootDir
            | std::path::Component::Prefix(_)
            | std::path::Component::Normal(_) => normalized.push(component.as_os_str()),
        }
    }
    Some(normalized)
}

pub(crate) fn validate_module_path_and_operand(
    plan: &crate::InvocationPlan,
    binding: &crate::PlanBinding,
    module_name: &str,
    artifact_path: Option<&str>,
) -> Result<(), String> {
    let Some(input_path) = plan.input_files.first() else {
        return Err("module name".into());
    };
    if !module_file_matches(input_path, module_name) {
        return Err("module name".into());
    }
    if let Some(artifact) = artifact_path
        && (artifact != input_path || !module_file_matches(artifact, module_name))
    {
        return Err("module name".into());
    }
    let input_norm = normalize_report_path(std::path::Path::new(input_path))
        .ok_or_else(|| "module name".to_string())?;
    match binding.driver() {
        Some(crate::LeanDriver::Direct) => {
            if plan.input_files.len() != 1 || plan.args.len() != 1 {
                return Err("module name".into());
            }
            let operand = std::path::Path::new(&plan.args[0]);
            if path_has_cur_or_parent(operand) {
                return Err("module name".into());
            }
            let resolved = match plan.working_directory.as_deref() {
                Some(directory) => {
                    if operand.is_absolute() {
                        return Err("module name".into());
                    }
                    let directory = std::path::Path::new(directory);
                    if path_has_cur_or_parent(directory) {
                        return Err("module name".into());
                    }
                    normalize_report_path(&directory.join(operand))
                        .ok_or_else(|| "module name".to_string())?
                }
                None => normalize_report_path(operand).ok_or_else(|| "module name".to_string())?,
            };
            if resolved != input_norm {
                return Err("module name".into());
            }
        }
        Some(crate::LeanDriver::LakeEnv) => {
            if plan.input_files.len() != 3 || plan.args.len() != 3 {
                return Err("module name".into());
            }
            let [env, _lean_executable, operand] = plan.args.as_slice() else {
                return Err("module name".into());
            };
            if env != "env" {
                return Err("module name".into());
            }
            let operand = std::path::Path::new(operand);
            if operand.is_absolute() || path_has_cur_or_parent(operand) {
                return Err("module name".into());
            }
            crate::command::validate_relative_lean_module(operand)
                .map_err(|_| "module name".to_string())?;
            let Some(directory) = plan.working_directory.as_deref() else {
                return Err("module name".into());
            };
            let directory = std::path::Path::new(directory);
            if path_has_cur_or_parent(directory)
                || plan
                    .input_files
                    .iter()
                    .any(|path| path_has_cur_or_parent(std::path::Path::new(path)))
            {
                return Err("module name".into());
            }
            let expected_module = normalize_report_path(&directory.join(operand))
                .ok_or_else(|| "module name".to_string())?;
            if expected_module != input_norm {
                return Err("module name".into());
            }
            let expected_lakefile = normalize_report_path(&directory.join("lakefile.lean"))
                .ok_or_else(|| "module name".to_string())?;
            let lakefile = normalize_report_path(std::path::Path::new(&plan.input_files[1]))
                .ok_or_else(|| "module name".to_string())?;
            if lakefile != expected_lakefile {
                return Err("module name".into());
            }
            let expected_toolchain = normalize_report_path(&directory.join("lean-toolchain"))
                .ok_or_else(|| "module name".to_string())?;
            let toolchain = normalize_report_path(std::path::Path::new(&plan.input_files[2]))
                .ok_or_else(|| "module name".to_string())?;
            if toolchain != expected_toolchain {
                return Err("module name".into());
            }
        }
        Some(crate::LeanDriver::LakeBuild) | None => return Err("module name".into()),
    }
    Ok(())
}

fn validate_module_binding(
    result: &ExecutionResult,
    label: Option<&str>,
    artifact_path: Option<&str>,
    expected_source_digest: Option<&str>,
    export_failure: Option<&str>,
) -> Result<String, String> {
    let Some(binding) = result.plan.binding.as_ref() else {
        return Err("unbound".into());
    };
    let Some(module_name) = binding.module() else {
        return Err("module name".into());
    };
    let module_name = module_name.to_string();
    if let Some(label) = label
        && label != module_name
    {
        return Err("module name".into());
    }
    validate_module_path_and_operand(&result.plan, binding, &module_name, artifact_path)?;
    let Some(actual_source) = binding.input_digests().first() else {
        return Err("artifact".into());
    };
    if let Some(expected) = expected_source_digest
        && actual_source != expected
    {
        return Err("artifact".into());
    }
    if let Some(reason) = export_failure {
        return Err(reason.to_string());
    }
    Ok(module_name)
}

fn module_certificate(
    result: &ExecutionResult,
    module_name: &str,
    artifact_path: Option<String>,
    theorem_count: usize,
) -> Certificate {
    let mut cert = Certificate::new(
        <crate::LeanCertificate as crate::VerificationBackend>::NAME,
        format!("Lean module {module_name}"),
        crate::LeanCertificate::module_ref(module_name),
    )
    .with_notes(format!(
        "verified module containing {theorem_count} theorem(s)"
    ));
    if let Some(version) = &result.backend_version {
        cert = cert.with_backend_version(version.clone());
    }
    if let Some(path) = artifact_path.or_else(|| result.plan.input_files.first().cloned()) {
        cert = cert.with_artifact_path(path);
    }
    cert
}

fn module_check_core(
    result: Option<&ExecutionResult>,
    expected_digests: Result<Vec<String>, crate::ObligationError>,
    label: Option<&str>,
    artifact_path: Option<String>,
    expected_source_digest: Option<&str>,
    export_failure: Option<&str>,
) -> (SlotCheck, LeanOrigin) {
    module_check_core_with_trust(
        result,
        expected_digests,
        label,
        artifact_path,
        expected_source_digest,
        export_failure,
        || result.is_some_and(ExecutionResult::is_trusted_success),
    )
}

fn module_check_core_with_trust<F: FnOnce() -> bool>(
    result: Option<&ExecutionResult>,
    expected_digests: Result<Vec<String>, crate::ObligationError>,
    label: Option<&str>,
    artifact_path: Option<String>,
    expected_source_digest: Option<&str>,
    export_failure: Option<&str>,
    trusted_success: F,
) -> (SlotCheck, LeanOrigin) {
    let Some(result) = result else {
        return (SlotCheck::Absent, LeanOrigin::None);
    };
    match checking_evidence_status(result) {
        CheckingEvidence::DryRun => return (SlotCheck::DryRun, LeanOrigin::None),
        CheckingEvidence::Proceed => {}
        CheckingEvidence::WrongSlot(reason) => {
            return (SlotCheck::WrongSlot(reason), LeanOrigin::ResultShared);
        }
        CheckingEvidence::Unbound => return (SlotCheck::Unbound, LeanOrigin::ResultShared),
    }
    if result.plan.kind != CommandKind::Lean {
        return (
            SlotCheck::WrongSlot("kind".into()),
            LeanOrigin::ResultShared,
        );
    }
    let Some(binding) = &result.plan.binding else {
        return (SlotCheck::Unbound, LeanOrigin::ResultShared);
    };
    if binding.backend() != CommandKind::Lean {
        return (
            SlotCheck::WrongSlot("kind".into()),
            LeanOrigin::ResultShared,
        );
    }
    if binding.position().is_some() {
        return (
            SlotCheck::WrongSlot("position".into()),
            LeanOrigin::ResultShared,
        );
    }
    if result.plan.obligation_id.is_some() {
        return (
            SlotCheck::WrongSlot("position".into()),
            LeanOrigin::ResultShared,
        );
    }
    let expected = match expected_digests {
        Ok(expected) => expected,
        Err(error) => {
            return (
                SlotCheck::WrongSlot(format!("invalid: {error}")),
                LeanOrigin::ModuleGlobal,
            );
        }
    };
    if binding.statement_digests() != expected.as_slice() {
        return (
            SlotCheck::WrongSlot("statement".into()),
            LeanOrigin::ModuleStatementGlobal,
        );
    }
    let module_name = match validate_module_binding(
        result,
        label,
        artifact_path.as_deref(),
        expected_source_digest,
        export_failure,
    ) {
        Ok(name) => name,
        Err(reason) => return (SlotCheck::WrongSlot(reason), LeanOrigin::ModuleIdentity),
    };
    let Some(expected_artifact) = binding.input_digests().first() else {
        return (
            SlotCheck::WrongSlot("artifact".into()),
            LeanOrigin::ResultShared,
        );
    };
    if result.artifact_digest_at_execution.as_deref() != Some(expected_artifact.as_str()) {
        return (
            SlotCheck::WrongSlot("artifact".into()),
            LeanOrigin::ResultShared,
        );
    }
    if result.status == ExecutionStatus::Failure {
        return (SlotCheck::Failed, LeanOrigin::ResultShared);
    }
    if !trusted_success() {
        return (SlotCheck::Untrusted, LeanOrigin::ResultShared);
    }
    (
        SlotCheck::Certified(module_certificate(
            result,
            &module_name,
            artifact_path,
            expected.len(),
        )),
        LeanOrigin::None,
    )
}

/// Equivalent to the Lean branch of `ExecutionResult::is_trusted_success`,
/// reusing a Lean parse computed once for the current report evaluation.
fn lean_trusted_success(result: &ExecutionResult, parsed: &LeanOutput) -> bool {
    if result.is_observed() && !result.observation_matches() {
        return false;
    }
    if result.output_truncated {
        return false;
    }
    if result.exit_code != Some(0) {
        return false;
    }
    let clean = parsed.error_count() == 0 && parsed.sorry_count == 0;
    let classified = if clean {
        ExecutionStatus::Success
    } else {
        ExecutionStatus::Failure
    };
    if classified != result.status {
        return false;
    }
    if let Some(cache) = &result.lean_output
        && *cache != *parsed
    {
        return false;
    }
    let policy = result.verification_policy();
    if !policy.accepts(result.status) {
        return false;
    }
    clean
}

#[cfg(test)]
std::thread_local! {
    static LEAN_PARSE_CALLS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

fn parse_current_lean_output(result: &ExecutionResult) -> Option<LeanOutput> {
    #[cfg(test)]
    LEAN_PARSE_CALLS.with(|calls| calls.set(calls.get() + 1));
    result.parsed_lean_output()
}

/// Transcript-derived attribution requires execution evidence independent of
/// the transcript itself. An observation receipt suffices. For non-dry
/// unobserved results, a matching execution artifact digest also suffices.
/// Unobserved dry runs keep canonical mapping/witness validation, but their
/// stdout/stderr never drives row or module theorem-failure attribution:
/// the public digest field is not evidence of a dry execution.
fn transcript_attribution_allowed(result: Option<&ExecutionResult>) -> bool {
    matches!(
        result,
        Some(result)
            if result.is_observed()
                || (result.status != ExecutionStatus::DryRun
                    && result.artifact_digest_at_execution.is_some())
    )
}

/// Mirror `ExecutionResult::certificate_for` with a trust decision computed
/// once per report evaluation, so shared module results do not re-parse their
/// transcript for every row.
fn certificate_for_row_with_trust(
    result: &ExecutionResult,
    position: usize,
    obligation: &Obligation,
    trusted_success: bool,
) -> Result<Option<Certificate>, crate::TrustError> {
    if let Some(rejection) = result.rejection_reason() {
        return Err(crate::TrustError::Rejected {
            reason: rejection.to_string(),
        });
    }
    if !result.is_observed() {
        return Err(crate::TrustError::Unobserved);
    }
    if !result.observation_matches() {
        return Err(crate::TrustError::ExecutionChanged);
    }
    let Some(binding) = &result.plan.binding else {
        return Err(crate::TrustError::Unbound);
    };
    if result.authority() != ExecutionAuthority::CheckingInvocation {
        return Err(crate::TrustError::NotChecking);
    }
    if binding.backend() != result.plan.kind {
        return Err(crate::TrustError::Mismatch {
            expected: format!("{:?}", binding.backend()),
            found: Some(format!("{:?}", result.plan.kind)),
        });
    }
    crate::runner::validate_direct_identity(&result.plan, binding, position)?;
    let expected = obligation.digest().map_err(crate::TrustError::Invalid)?;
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
        return Err(crate::TrustError::Mismatch {
            expected,
            found: Some(format!(
                "position {:?}, statement digests {:?}",
                binding.position(),
                binding.statement_digests()
            )),
        });
    };
    let Some(expected_artifact) = binding.input_digests().first() else {
        return Err(crate::TrustError::ArtifactMismatch {
            expected: "a bound artifact digest".into(),
            found: None,
        });
    };
    if result.artifact_digest_at_execution.as_deref() != Some(expected_artifact.as_str()) {
        return Err(crate::TrustError::ArtifactMismatch {
            expected: expected_artifact.clone(),
            found: result.artifact_digest_at_execution.clone(),
        });
    }
    if !trusted_success {
        return Ok(None);
    }
    let backend = match result.plan.kind {
        CommandKind::Smt => <crate::SmtCertificate as crate::VerificationBackend>::NAME,
        CommandKind::Lean => <crate::LeanCertificate as crate::VerificationBackend>::NAME,
        CommandKind::Kani => <crate::KaniCertificate as crate::VerificationBackend>::NAME,
    };
    let weight = result.verification_policy().witness_suffix;
    let witness = match theorem_index {
        Some(index) => format!("{}:{}:{}", result.plan.executable, weight, index),
        None => format!("{}:{}", result.plan.executable, weight),
    };
    let artifact_path = result.plan.input_files.first().cloned();
    let mut certificate =
        Certificate::new(backend, obligation.summary(), witness).with_obligation_digest(expected);
    if let Some(version) = &result.backend_version {
        certificate = certificate.with_backend_version(version.clone());
    }
    if let Some(path) = artifact_path {
        certificate = certificate.with_artifact_path(path);
    }
    Ok(Some(certificate))
}

/// Check the Lean module slot against the bundle's entire ordered theorem
/// digest list, its binding and the observed artifact digest.
pub fn module_check(result: Option<&ExecutionResult>, bundle: &ObligationBundle) -> SlotCheck {
    let Some(result) = result else {
        return SlotCheck::Absent;
    };
    let expected = bundle
        .obligations()
        .iter()
        .map(Obligation::digest)
        .collect::<Result<Vec<_>, _>>();
    let binding_module = result
        .plan
        .binding
        .as_ref()
        .and_then(|binding| binding.module())
        .map(String::from);
    let (source_digest, export_error) = match binding_module {
        Some(name) => match crate::export_lean_bundle_structured(&name, bundle) {
            Ok(export) => (Some(sha256_hex(export.source.as_bytes())), None),
            Err(error) => (None, Some(format!("invalid: {error}"))),
        },
        None => (None, None),
    };
    module_check_core(
        Some(result),
        expected,
        None,
        None,
        source_digest.as_deref(),
        export_error.as_deref(),
    )
    .0
}

/// Per-obligation verification report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObligationReport {
    pub obligation_id: usize,
    pub obligation: Obligation,
    pub obligation_name: String,
    pub summary: String,
    pub artifact_path: Option<String>,
    pub lean_theorem_ref: Option<String>,
    pub lean_diagnostics: Vec<String>,
    pub result: Option<ExecutionResult>,
    pub certificate: Option<Certificate>,
    pub kani_result: Option<ExecutionResult>,
    pub kani_certificate: Option<Certificate>,
    pub lean_certificate: Option<Certificate>,
}

impl ObligationReport {
    pub fn status(&self) -> Option<ExecutionStatus> {
        self.result.as_ref().map(|result| result.status)
    }

    /// True when the standalone row outcome is genuinely Unrun or DryRun.
    /// A dry SMT slot with wrong metadata, or a Kani-only certified row, is
    /// not unrun.
    pub fn unrun(&self) -> bool {
        matches!(
            self.standalone_outcome(),
            RowOutcome::Unrun | RowOutcome::DryRun
        )
    }

    pub fn smt_check(&self) -> SlotCheck {
        check_slot(
            self.result.as_ref(),
            CommandKind::Smt,
            Some(self.obligation_id),
            &self.obligation,
        )
    }

    pub fn kani_check(&self) -> SlotCheck {
        check_slot(
            self.kani_result.as_ref(),
            CommandKind::Kani,
            Some(self.obligation_id),
            &self.obligation,
        )
    }

    /// Standalone detached rows have no module context: metadata never
    /// certifies Lean. A wrong digest preserves `statement`; otherwise
    /// attached metadata is a bare-certificate failure.
    pub fn lean_check(&self) -> SlotCheck {
        let Some(certificate) = &self.lean_certificate else {
            return SlotCheck::Absent;
        };
        if let Err(reason) = metadata_subject_check(certificate, self) {
            return SlotCheck::WrongSlot(reason);
        }
        // Detached metadata never certifies: every otherwise-valid attached
        // certificate (including a wrong backend) is one bare-certificate
        // failure at this single return.
        SlotCheck::WrongSlot("bare certificate".into())
    }

    fn standalone_outcome(&self) -> RowOutcome {
        row_outcome_from_checks(
            &self.smt_check(),
            &self.kani_check(),
            &self.lean_check(),
            self.result.as_ref(),
            self.kani_result.as_ref(),
            false,
        )
    }

    /// Whether this row's SMT result certifies the requested position and
    /// obligation; bare certificates and row metadata are not evidence.
    pub fn succeeded_for(&self, position: usize, obligation: &Obligation) -> bool {
        matches!(
            check_slot(
                self.result.as_ref(),
                CommandKind::Smt,
                Some(position),
                obligation
            ),
            SlotCheck::Certified(_)
        )
    }

    /// A trusted success only: a certified SMT slot for this row, delegating
    /// through its own obligation id and obligation.
    pub fn succeeded(&self) -> bool {
        self.succeeded_for(self.obligation_id, &self.obligation)
    }

    pub fn to_json(&self) -> String {
        let smt = self.smt_check();
        let kani = self.kani_check();
        let lean = self.lean_check();
        let outcome = self.standalone_outcome().as_str();
        format!(
            "{{\"id\":{},\"name\":\"{}\",\"summary\":\"{}\",\"status\":\"{}\",\"outcome\":\"{}\",\"artifact_path\":{},\"lean_diagnostics\":{},\"smt\":{},\"kani\":{},\"lean\":{}}}",
            self.obligation_id,
            crate::json::escape_string(&self.obligation_name),
            crate::json::escape_string(&self.summary),
            self.status()
                .map(|status| format!("{status:?}"))
                .unwrap_or_else(|| "None".into()),
            outcome,
            self.artifact_path
                .as_ref()
                .map(|path| format!("\"{}\"", crate::json::escape_string(path)))
                .unwrap_or_else(|| "null".into()),
            render_string_array_json(&self.lean_diagnostics),
            render_backend_json(self.result.as_ref(), &smt, None),
            render_backend_json(self.kani_result.as_ref(), &kani, None),
            render_backend_json(None, &lean, None)
        )
    }

    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "# Obligation Report");
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "- Name: {}",
            markdown_escape_text(&self.obligation_name)
        );
        let _ = writeln!(out, "- Summary: {}", markdown_escape_text(&self.summary));
        let _ = writeln!(
            out,
            "- Status: {}",
            markdown_escape_text(
                &self
                    .status()
                    .map(|status| format!("{status:?}"))
                    .unwrap_or_else(|| "None".into())
            )
        );
        let _ = writeln!(
            out,
            "- SMT: {}",
            markdown_escape_text(&render_backend_markdown(
                self.result.as_ref(),
                &self.smt_check()
            ))
        );
        let _ = writeln!(
            out,
            "- Kani: {}",
            markdown_escape_text(&render_backend_markdown(
                self.kani_result.as_ref(),
                &self.kani_check()
            ))
        );
        let _ = writeln!(
            out,
            "- Lean: {}",
            markdown_escape_text(&render_backend_markdown(None, &self.lean_check()))
        );
        out
    }
}

/// Report for the generated Lean module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleReport {
    pub module_name: String,
    pub artifact_path: Option<String>,
    pub theorem_refs: Vec<String>,
    /// Original `LeanTheorem` mapping retained for attribution.
    pub theorems: Vec<LeanTheorem>,
    pub prelude_imports: Vec<String>,
    pub prelude_aliases: Vec<String>,
    pub diagnostics: Vec<String>,
    pub theorem_failures: Vec<String>,
    pub result: Option<ExecutionResult>,
    pub certificate: Option<Certificate>,
    /// Preflight or independent module-level Lean refusal stored alongside
    /// any current result.
    pub module_failure: Option<String>,
    /// Failure from validating the public Lean export against the bound
    /// source, if any.
    pub export_failure: Option<String>,
    /// SHA-256 digest of the source bound to this module report.
    pub source_digest: Option<String>,
}

impl ModuleReport {
    pub fn status(&self) -> Option<ExecutionStatus> {
        self.result.as_ref().map(|result| result.status)
    }
}

fn backend_status_name(status: ExecutionStatus) -> String {
    format!("{status:?}").to_ascii_lowercase()
}

fn render_string_array_json(values: &[String]) -> String {
    let entries = values
        .iter()
        .map(|value| format!("\"{}\"", crate::json::escape_string(value)))
        .collect::<Vec<_>>()
        .join(",");
    format!("[{entries}]")
}

fn render_backend_json(
    result: Option<&ExecutionResult>,
    check: &SlotCheck,
    name: Option<&str>,
) -> String {
    let outcome = check_outcome(check, result);
    let trusted = matches!(check, SlotCheck::Certified(_));
    let reason = failure_reason(check);
    let (status, exit_code, artifact) = match result {
        None => {
            let status = if reason.is_some() { "failure" } else { "unrun" };
            (status.to_string(), None, None)
        }
        Some(result) => (
            backend_status_name(result.status),
            Some(
                result
                    .exit_code
                    .map(|code| code.to_string())
                    .unwrap_or_else(|| "null".into()),
            ),
            Some(
                result
                    .plan
                    .input_files
                    .first()
                    .map(|path| format!("\"{}\"", crate::json::escape_string(path)))
                    .unwrap_or_else(|| "null".into()),
            ),
        ),
    };
    let reasons = reason
        .map(|reason| format!("\"{}\"", crate::json::escape_string(&reason)))
        .unwrap_or_else(|| "null".into());
    let mut out = format!(
        "{{\"status\":\"{}\",\"outcome\":\"{}\",\"trusted\":{},\"reason\":{}",
        crate::json::escape_string(&status),
        outcome,
        trusted,
        reasons
    );
    if let (Some(exit_code), Some(artifact)) = (exit_code, artifact) {
        let _ = write!(
            out,
            ",\"exit_code\":{},\"artifact\":{}",
            exit_code, artifact
        );
    }
    if let Some(name) = name {
        let _ = write!(out, ",\"name\":\"{}\"", crate::json::escape_string(name));
    }
    out.push('}');
    out
}

fn render_backend_markdown(result: Option<&ExecutionResult>, check: &SlotCheck) -> String {
    let outcome = check_outcome(check, result);
    let trusted = matches!(check, SlotCheck::Certified(_));
    let reason = failure_reason(check).unwrap_or_else(|| "null".into());
    match result {
        None => {
            let status = if failure_reason(check).is_some() {
                "failure"
            } else {
                "unrun"
            };
            format!(
                "{} (trusted={}, outcome={}, exit=-, artifact=-, reason={})",
                status, trusted, outcome, reason
            )
        }
        Some(result) => {
            let exit_code = result
                .exit_code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "-".into());
            let artifact = result
                .plan
                .input_files
                .first()
                .map(String::as_str)
                .unwrap_or("-");
            format!(
                "{} (trusted={}, outcome={}, exit={}, artifact={}, reason={})",
                backend_status_name(result.status),
                trusted,
                outcome,
                exit_code,
                artifact,
                reason
            )
        }
    }
}

fn effective_slot_check(base: &SlotCheck, extra_reasons: &[String]) -> SlotCheck {
    if extra_reasons.is_empty() {
        return base.clone();
    }
    let mut reasons: Vec<String> = Vec::new();
    if let Some(reason) = failure_reason(base) {
        reasons.push(reason);
    }
    for reason in extra_reasons {
        if !reasons.contains(reason) {
            reasons.push(reason.clone());
        }
    }
    SlotCheck::WrongSlot(reasons.join("; "))
}

fn markdown_escape_text(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let last = chars.len().saturating_sub(1);
    let mut out = String::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        match ch {
            '\r' => {
                if index + 1 < chars.len() && chars[index + 1] == '\n' {
                    index += 1;
                }
                out.push_str("<br>");
            }
            '\n' => out.push_str("<br>"),
            '&' => out.push_str("&amp;"),
            '\\' => out.push_str("&#92;"),
            '|' => out.push_str("&#124;"),
            '`' => out.push_str("&#96;"),
            '*' => out.push_str("&#42;"),
            '_' => out.push_str("&#95;"),
            '[' => out.push_str("&#91;"),
            ']' => out.push_str("&#93;"),
            '#' => out.push_str("&#35;"),
            '-' => out.push_str("&#45;"),
            '+' => out.push_str("&#43;"),
            '!' => out.push_str("&#33;"),
            '~' => out.push_str("&#126;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            ' ' if index == 0 || index == last => out.push_str("&#32;"),
            other => out.push(other),
        }
        index += 1;
    }
    out
}

fn row_outcome_from_checks(
    smt: &SlotCheck,
    kani: &SlotCheck,
    lean: &SlotCheck,
    smt_result: Option<&ExecutionResult>,
    kani_result: Option<&ExecutionResult>,
    row_extra_failure: bool,
) -> RowOutcome {
    let failed_execution = [smt_result, kani_result]
        .into_iter()
        .flatten()
        .any(|result| {
            result.status == ExecutionStatus::Failure
                && !matches!(checking_evidence_status(result), CheckingEvidence::DryRun)
        });
    if row_extra_failure
        || is_failed_check(smt)
        || is_failed_check(kani)
        || is_failed_check(lean)
        || failed_execution
    {
        return RowOutcome::Failed;
    }
    if matches!(smt, SlotCheck::Certified(_))
        || matches!(kani, SlotCheck::Certified(_))
        || matches!(lean, SlotCheck::Certified(_))
    {
        return RowOutcome::Certified;
    }
    if matches!(smt, SlotCheck::DryRun)
        || matches!(kani, SlotCheck::DryRun)
        || matches!(lean, SlotCheck::DryRun)
    {
        return RowOutcome::DryRun;
    }
    RowOutcome::Unrun
}

fn preflight_result(plan: &crate::InvocationPlan, reason: &str) -> ExecutionResult {
    wrong_subject_result(plan, reason)
}

fn wrong_subject_result(plan: &crate::InvocationPlan, reason: &str) -> ExecutionResult {
    ExecutionResult::from_fields(ExecutionResultFields {
        plan: plan.clone(),
        status: ExecutionStatus::Failure,
        stdout: String::new(),
        stderr: format!("wrong subject: {reason}"),
        exit_code: None,
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    })
    .with_rejection(ExecutionRejection::WrongSubject(reason.to_string()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RouteKind {
    RowSmt(usize),
    RowKani(usize),
    RowLean(usize),
    Module,
    Global,
}

#[derive(Debug, Clone)]
struct PlanDescriptor<'a> {
    index: usize,
    plan: &'a crate::InvocationPlan,
    route: RouteKind,
    backend: &'static str,
    reason: Option<String>,
}

fn backend_name(kind: CommandKind) -> &'static str {
    match kind {
        CommandKind::Smt => "smt",
        CommandKind::Kani => "kani",
        CommandKind::Lean => "lean",
    }
}

fn artifact_module_name(artifacts: &ArtifactBatch) -> Option<String> {
    let root = std::path::Path::new(&artifacts.root);
    let root_lakefile = root.join("lakefile.lean");
    artifacts
        .records
        .iter()
        .find(|record| {
            record.kind == ArtifactKind::Lean
                && record.path.ends_with(".lean")
                && std::path::Path::new(&record.path) != root_lakefile
        })
        .map(|record| record.name.clone())
}

fn descriptor_module_name(desc: &PlanDescriptor<'_>, fallback: &str) -> String {
    desc.plan
        .binding
        .as_ref()
        .and_then(|binding| binding.module())
        .map(String::from)
        .or_else(|| {
            desc.plan.input_files.first().and_then(|path| {
                std::path::Path::new(path)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(String::from)
            })
        })
        .unwrap_or_else(|| fallback.to_string())
}

fn validate_module_records(
    artifacts: &ArtifactBatch,
    plan: &crate::InvocationPlan,
    module_name: &str,
) -> Result<(), String> {
    let Some(input_path) = plan.input_files.first() else {
        return Err("module name".into());
    };
    if !module_file_matches(input_path, module_name) {
        return Err("module name".into());
    }
    let root = std::path::Path::new(&artifacts.root);
    let root_lakefile = root.join("lakefile.lean");
    let source_records: Vec<&ArtifactRecord> = artifacts
        .records
        .iter()
        .filter(|record| {
            record.kind == ArtifactKind::Lean
                && record.path.ends_with(".lean")
                && std::path::Path::new(&record.path) != root_lakefile
        })
        .collect();
    let mut candidates: Vec<&ArtifactRecord> = source_records
        .into_iter()
        .filter(|record| {
            record.name == module_name
                || record.path == *input_path
                || std::path::Path::new(&record.path)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    == Some(module_name)
        })
        .collect();
    if candidates.len() != 1 {
        return Err("module name".into());
    }
    let record = candidates.remove(0);
    if record.name != module_name
        || record.path != *input_path
        || !module_file_matches(&record.path, module_name)
    {
        return Err("module name".into());
    }
    Ok(())
}

fn expected_digest_vector(
    expected_digests: &[Result<String, crate::ObligationError>],
) -> Result<Vec<String>, String> {
    expected_digests
        .iter()
        .map(|entry| entry.clone().map_err(|error| format!("invalid: {error}")))
        .collect()
}

fn validate_module_plan(
    plan: &crate::InvocationPlan,
    binding: &crate::PlanBinding,
    bundle: &ObligationBundle,
    expected_digests: &[Result<String, crate::ObligationError>],
    artifacts: &ArtifactBatch,
) -> Result<(), String> {
    if plan.kind != CommandKind::Lean {
        return Err("kind".into());
    }
    if binding.position().is_some() {
        return Err("position".into());
    }
    let Some(module_name) = binding.module() else {
        return Err("module name".into());
    };
    let expected = expected_digest_vector(expected_digests)?;
    if binding.statement_digests() != expected {
        return Err("statement".into());
    }
    validate_module_path_and_operand(plan, binding, module_name, None)?;
    validate_module_records(artifacts, plan, module_name)?;
    let export = crate::export_lean_bundle_structured(module_name, bundle)
        .map_err(|error| format!("invalid: {error}"))?;
    let source_digest = sha256_hex(export.source.as_bytes());
    if binding.input_digests().first().map(String::as_str) != Some(source_digest.as_str()) {
        return Err("artifact".into());
    }
    if let Some(public_export) = &artifacts.lean_export {
        if public_export.module_name != export.module_name {
            return Err("module name".into());
        }
        if public_export.source != export.source
            || public_export.theorems != export.theorems
            || public_export.prelude != export.prelude
        {
            return Err("artifact".into());
        }
    }
    Ok(())
}

fn plan_descriptor<'a>(
    index: usize,
    plan: &'a crate::InvocationPlan,
    bundle: &ObligationBundle,
    expected_digests: &[Result<String, crate::ObligationError>],
    artifacts: &ArtifactBatch,
) -> PlanDescriptor<'a> {
    let row_count = bundle.obligations().len();
    let sealed = plan.binding.as_ref().map(|binding| binding.backend());
    let claimed = plan.obligation_id;

    match claimed {
        Some(id) if id >= row_count => {
            let backend = sealed.unwrap_or(plan.kind);
            PlanDescriptor {
                index,
                plan,
                route: RouteKind::Global,
                backend: backend_name(backend),
                reason: Some("position".into()),
            }
        }
        Some(id) => {
            if sealed == Some(CommandKind::Lean)
                || (sealed.is_none() && plan.kind == CommandKind::Lean)
            {
                let reason = if let Some(sealed_kind) = sealed {
                    if plan.kind != sealed_kind {
                        "kind"
                    } else {
                        "position"
                    }
                } else {
                    "position"
                };
                return PlanDescriptor {
                    index,
                    plan,
                    route: RouteKind::RowLean(id),
                    backend: "lean",
                    reason: Some(reason.into()),
                };
            }
            let slot_kind = sealed.unwrap_or(plan.kind);
            let route = match slot_kind {
                CommandKind::Smt => RouteKind::RowSmt(id),
                CommandKind::Kani => RouteKind::RowKani(id),
                CommandKind::Lean => RouteKind::RowLean(id),
            };
            let backend = backend_name(slot_kind);
            let reason = if sealed.is_none() {
                Some("unbound".into())
            } else if let Some(sealed_kind) = sealed
                && plan.kind != sealed_kind
            {
                Some("kind".into())
            } else if let Some(binding) = plan.binding.as_ref() {
                if binding.position() != Some(id) {
                    Some("position".into())
                } else if binding.statement_digests().len() != 1 {
                    Some("statement".into())
                } else {
                    match expected_digests.get(id) {
                        Some(Ok(expected)) => {
                            if binding.statement_digests().first() != Some(expected) {
                                Some("statement".into())
                            } else {
                                None
                            }
                        }
                        Some(Err(error)) => Some(format!("invalid: {error}")),
                        None => Some("position".into()),
                    }
                }
            } else {
                Some("unbound".into())
            };
            PlanDescriptor {
                index,
                plan,
                route,
                backend,
                reason,
            }
        }
        None => {
            if sealed == Some(CommandKind::Lean)
                || (sealed.is_none() && plan.kind == CommandKind::Lean)
            {
                let reason = if let Some(binding) = plan.binding.as_ref() {
                    validate_module_plan(plan, binding, bundle, expected_digests, artifacts).err()
                } else {
                    Some("unbound".into())
                };
                return PlanDescriptor {
                    index,
                    plan,
                    route: RouteKind::Module,
                    backend: "lean",
                    reason,
                };
            }
            if sealed.is_none() {
                return PlanDescriptor {
                    index,
                    plan,
                    route: RouteKind::Global,
                    backend: backend_name(plan.kind),
                    reason: Some("unbound".into()),
                };
            }
            let sealed_kind = sealed.expect("sealed kind");
            let route = match plan.binding.as_ref().and_then(|binding| binding.position()) {
                Some(position) if position < row_count => match sealed_kind {
                    CommandKind::Smt => RouteKind::RowSmt(position),
                    CommandKind::Kani => RouteKind::RowKani(position),
                    CommandKind::Lean => RouteKind::RowLean(position),
                },
                _ => RouteKind::Global,
            };
            PlanDescriptor {
                index,
                plan,
                route,
                backend: backend_name(sealed_kind),
                reason: Some("position".into()),
            }
        }
    }
}

fn run_checked(runner: &impl VerifierRunner, plan: &crate::InvocationPlan) -> ExecutionResult {
    runner.run(plan).for_requested_plan(plan)
}

fn run_row_plan(
    runner: &impl VerifierRunner,
    plan: &crate::InvocationPlan,
    row: usize,
) -> ExecutionResult {
    if let Some(binding) = &plan.binding
        && binding.position() != Some(row)
    {
        return wrong_subject_result(plan, "position");
    }
    run_checked(runner, plan)
}

fn certificate_from_check(check: SlotCheck, artifact_path: Option<String>) -> Option<Certificate> {
    match check {
        SlotCheck::Certified(mut cert) => {
            if cert.artifact_path.is_none()
                && let Some(path) = artifact_path
            {
                cert = cert.with_artifact_path(path);
            }
            Some(cert)
        }
        _ => None,
    }
}

fn is_subject_reason(reason: &str) -> bool {
    matches!(reason, "kind" | "position" | "statement" | "artifact")
        || reason.starts_with("invalid:")
}

fn evaluate_slot(
    result: ExecutionResult,
    expected_kind: CommandKind,
    position: usize,
    obligation: &Obligation,
) -> ExecutionResult {
    match check_slot(Some(&result), expected_kind, Some(position), obligation) {
        SlotCheck::WrongSlot(reason) if is_subject_reason(&reason) => {
            result.with_rejection(ExecutionRejection::WrongSubject(reason))
        }
        SlotCheck::Unbound => {
            result.with_rejection(ExecutionRejection::WrongSubject("unbound".into()))
        }
        _ => result,
    }
}

fn export_failure_for(
    artifacts: &ArtifactBatch,
    canonical: Option<&crate::LeanExport>,
) -> Option<String> {
    let (Some(artifacts_export), Some(canonical)) = (&artifacts.lean_export, canonical) else {
        return None;
    };
    if artifacts_export.module_name != canonical.module_name {
        return Some("module name".into());
    }
    if artifacts_export.source != canonical.source
        || artifacts_export.theorems != canonical.theorems
        || artifacts_export.prelude != canonical.prelude
    {
        return Some("artifact".into());
    }
    None
}

/// Route and preflight all supplied plans, execute only accepted plans, and
/// attach every result or refusal back to the report.
pub fn execute_report(
    bundle: &ObligationBundle,
    artifacts: &ArtifactBatch,
    runner: &impl VerifierRunner,
) -> VerificationReport {
    let expected_digests: Vec<Result<String, crate::ObligationError>> = bundle
        .obligations()
        .iter()
        .map(Obligation::digest)
        .collect();
    let row_count = bundle.obligations().len();
    let mut descriptors = Vec::with_capacity(artifacts.plans.len());
    for (index, plan) in artifacts.plans.iter().enumerate() {
        descriptors.push(plan_descriptor(
            index,
            plan,
            bundle,
            &expected_digests,
            artifacts,
        ));
    }

    let mut smt_results: Vec<Option<ExecutionResult>> = vec![None; row_count];
    let mut kani_results: Vec<Option<ExecutionResult>> = vec![None; row_count];
    let mut module_result: Option<ExecutionResult> = None;
    let mut module_failure: Option<String> = None;
    let mut additional_pre: Vec<(usize, BackendFailure)> = Vec::new();

    let push_additional = |pre: &mut Vec<(usize, BackendFailure)>,
                           index: usize,
                           backend: &'static str,
                           obligation_id: Option<usize>,
                           name: String,
                           reason: String| {
        pre.push((
            index,
            BackendFailure {
                backend,
                obligation_id,
                name,
                reason,
            },
        ));
    };

    for desired in [CommandKind::Smt, CommandKind::Kani] {
        for row in 0..row_count {
            let group: Vec<&PlanDescriptor> = descriptors
                .iter()
                .filter(|desc| match (desired, desc.route) {
                    (CommandKind::Smt, RouteKind::RowSmt(id)) => id == row,
                    (CommandKind::Kani, RouteKind::RowKani(id)) => id == row,
                    _ => false,
                })
                .collect();
            if group.is_empty() {
                continue;
            }
            let valid_index = group
                .iter()
                .find(|desc| desc.reason.is_none())
                .map(|desc| desc.index);
            if let Some(valid_index) = valid_index {
                let desc = descriptors
                    .iter()
                    .find(|desc| desc.index == valid_index)
                    .expect("valid descriptor");
                let raw = run_row_plan(runner, desc.plan, row);
                let checked = evaluate_slot(raw, desired, row, &bundle.obligations()[row]);
                match desired {
                    CommandKind::Smt => smt_results[row] = Some(checked),
                    CommandKind::Kani => kani_results[row] = Some(checked),
                    CommandKind::Lean => unreachable!(),
                }
                let row_name = bundle.obligations()[row].name.clone();
                for desc in &group {
                    if desc.index == valid_index {
                        continue;
                    }
                    let reason = if desc.reason.is_some() {
                        desc.reason.clone().expect("invalid reason")
                    } else {
                        "duplicate plan".into()
                    };
                    push_additional(
                        &mut additional_pre,
                        desc.index,
                        desc.backend,
                        Some(row),
                        row_name.clone(),
                        reason,
                    );
                }
            } else {
                let first = group[0];
                let reason = first.reason.clone().expect("invalid reason");
                let synthetic = preflight_result(first.plan, &reason);
                match desired {
                    CommandKind::Smt => smt_results[row] = Some(synthetic),
                    CommandKind::Kani => kani_results[row] = Some(synthetic),
                    CommandKind::Lean => unreachable!(),
                }
                let row_name = bundle.obligations()[row].name.clone();
                for desc in group.iter().skip(1) {
                    push_additional(
                        &mut additional_pre,
                        desc.index,
                        desc.backend,
                        Some(row),
                        row_name.clone(),
                        desc.reason
                            .clone()
                            .unwrap_or_else(|| "duplicate plan".into()),
                    );
                }
            }
        }
    }

    // Malformed Lean row claims and other global refusals.
    let display_module = descriptors
        .iter()
        .filter_map(|desc| {
            desc.plan
                .binding
                .as_ref()
                .and_then(|binding| binding.module())
                .map(String::from)
        })
        .next()
        .or_else(|| artifact_module_name(artifacts))
        .unwrap_or_else(|| bundle.name.clone());
    for desc in &descriptors {
        match desc.route {
            RouteKind::RowLean(row) => {
                let reason = desc.reason.clone().unwrap_or_else(|| "position".into());
                let name = bundle
                    .obligations()
                    .get(row)
                    .map(|obligation| obligation.name.clone())
                    .unwrap_or_else(|| format!("obligation[{row}]"));
                push_additional(
                    &mut additional_pre,
                    desc.index,
                    "lean",
                    Some(row),
                    name,
                    reason,
                );
            }
            RouteKind::Global => {
                let reason = desc.reason.clone().unwrap_or_else(|| "position".into());
                let id = desc.plan.obligation_id;
                let name = desc
                    .plan
                    .input_files
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "global".into());
                push_additional(
                    &mut additional_pre,
                    desc.index,
                    desc.backend,
                    id,
                    name,
                    reason,
                );
            }
            _ => {}
        }
    }

    // Lean module group.
    let module_group: Vec<&PlanDescriptor> = descriptors
        .iter()
        .filter(|desc| desc.route == RouteKind::Module)
        .collect();
    let module_valid_index = module_group
        .iter()
        .find(|desc| desc.reason.is_none())
        .map(|desc| desc.index);
    let selected_module_descriptor = module_valid_index
        .and_then(|valid_index| descriptors.iter().find(|desc| desc.index == valid_index));
    if let Some(desc) = selected_module_descriptor {
        module_result = Some(run_checked(runner, desc.plan));
        for other in &module_group {
            if other.index == desc.index {
                continue;
            }
            let reason = other
                .reason
                .clone()
                .unwrap_or_else(|| "duplicate plan".into());
            push_additional(
                &mut additional_pre,
                other.index,
                "lean",
                None,
                descriptor_module_name(other, &display_module),
                reason,
            );
        }
    } else if !module_group.is_empty() {
        let first = module_group[0];
        module_failure = Some(first.reason.clone().unwrap_or_else(|| "position".into()));
        for desc in module_group.iter().skip(1) {
            let reason = desc
                .reason
                .clone()
                .unwrap_or_else(|| "duplicate plan".into());
            push_additional(
                &mut additional_pre,
                desc.index,
                "lean",
                None,
                descriptor_module_name(desc, &display_module),
                reason,
            );
        }
    }
    additional_pre.sort_by_key(|(index, _)| *index);
    let additional_failures: Vec<BackendFailure> = additional_pre
        .into_iter()
        .map(|(_, failure)| failure)
        .collect();

    // Derive report identity, mapping and path from the selected valid
    // module descriptor; individual refusals keep their own attribution.
    let identity_descriptor = selected_module_descriptor.or_else(|| module_group.first().copied());
    let module_binding_name = identity_descriptor.and_then(|desc| {
        desc.plan
            .binding
            .as_ref()
            .and_then(|binding| binding.module())
            .map(String::from)
    });
    let module_name = identity_descriptor
        .map(|desc| descriptor_module_name(desc, &display_module))
        .unwrap_or_else(|| display_module.clone());
    let canonical_export = module_binding_name
        .as_deref()
        .and_then(|name| crate::export_lean_bundle_structured(name, bundle).ok());
    let retained_theorems = canonical_export
        .as_ref()
        .map(|export| export.theorems.clone())
        .or_else(|| {
            artifacts
                .lean_export
                .as_ref()
                .map(|export| export.theorems.clone())
        })
        .unwrap_or_default();
    let source_digest = canonical_export
        .as_ref()
        .map(|export| sha256_hex(export.source.as_bytes()));
    let module_export_failure = if module_result.is_some() {
        export_failure_for(artifacts, canonical_export.as_ref())
    } else {
        None
    };
    let has_module_context = !module_group.is_empty()
        || artifacts
            .records
            .iter()
            .any(|record| record.kind == ArtifactKind::Lean);
    let module_artifact_path = if let Some(selected) = selected_module_descriptor {
        selected.plan.input_files.first().cloned()
    } else {
        let from_record = artifacts
            .records
            .iter()
            .find(|record| {
                record.kind == ArtifactKind::Lean
                    && record.name == module_name
                    && record.path.ends_with(".lean")
            })
            .map(|record| record.path.clone());
        from_record
            .or_else(|| identity_descriptor.and_then(|desc| desc.plan.input_files.first().cloned()))
    };
    let module_output = module_result.as_ref().and_then(parse_current_lean_output);
    let module_diagnostics = module_output
        .as_ref()
        .map(|output| {
            output
                .diagnostics
                .iter()
                .map(|diagnostic| diagnostic.message.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let theorem_refs = retained_theorems
        .iter()
        .map(|theorem| theorem.witness_ref(&module_name))
        .collect::<Vec<_>>();
    let theorem_failures = Vec::new();
    let prelude_source = canonical_export
        .as_ref()
        .map(|export| &export.prelude)
        .or_else(|| artifacts.lean_export.as_ref().map(|export| &export.prelude));
    let prelude_imports = prelude_source
        .map(|prelude| {
            prelude
                .imports
                .iter()
                .map(|import| import.module.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let prelude_aliases = prelude_source
        .map(|prelude| {
            prelude
                .aliases
                .iter()
                .map(|alias| format!("{} := {}", alias.alias, alias.target))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mut lean_module = has_module_context.then(|| ModuleReport {
        module_name: module_name.clone(),
        artifact_path: module_artifact_path.clone(),
        theorem_refs,
        theorems: retained_theorems.clone(),
        prelude_imports,
        prelude_aliases,
        diagnostics: module_diagnostics,
        theorem_failures,
        result: module_result.take(),
        certificate: None,
        module_failure,
        export_failure: module_export_failure,
        source_digest,
    });

    let mut obligations = Vec::with_capacity(row_count);
    for (id, obligation) in bundle.obligations().iter().enumerate() {
        let artifact_path = artifacts
            .record(ArtifactKind::Smt, id)
            .map(|record| record.path.clone());
        let kani_artifact_path = artifacts
            .record(ArtifactKind::Kani, id)
            .map(|record| record.path.clone());
        let smt_result = smt_results[id].take();
        let kani_result = kani_results[id].take();
        let smt_certificate = certificate_from_check(
            check_slot(smt_result.as_ref(), CommandKind::Smt, Some(id), obligation),
            artifact_path.clone(),
        );
        let kani_certificate = certificate_from_check(
            check_slot(
                kani_result.as_ref(),
                CommandKind::Kani,
                Some(id),
                obligation,
            ),
            kani_artifact_path,
        );
        obligations.push(ObligationReport {
            obligation_id: id,
            obligation: obligation.clone(),
            obligation_name: obligation.name.clone(),
            summary: obligation.summary(),
            artifact_path,
            lean_theorem_ref: None,
            lean_diagnostics: Vec::new(),
            result: smt_result,
            certificate: smt_certificate,
            kani_result,
            kani_certificate,
            lean_certificate: None,
        });
    }

    let mut report = VerificationReport {
        bundle_name: bundle.name.clone(),
        root: artifacts.root.clone(),
        obligations,
        lean_module: lean_module.take(),
        additional_failures,
    };

    // Construction-time snapshot attribution must use the same canonical
    // mapping guard as rendering, so foreign/opposite-order plans cannot
    // misattribute stored diagnostics or the CI sidecar. Validate once here
    // and share that operation-local result with the evaluation below.
    let construction_mapping = report.lean_module.as_ref().map(|module| {
        report.validate_theorem_mapping_with_row_refs(module, module.result.as_ref(), false)
    });
    match &construction_mapping {
        Some(MappingValidation::Valid(export)) => {
            let module_name = report
                .lean_module
                .as_ref()
                .map(|module| module.module_name.clone())
                .unwrap_or_default();
            let transcript_allowed = transcript_attribution_allowed(
                report
                    .lean_module
                    .as_ref()
                    .and_then(|module| module.result.as_ref()),
            );
            let (source_execution_digest, source_bound_digest) = report
                .lean_module
                .as_ref()
                .and_then(|module| module.result.as_ref())
                .map(|result| {
                    (
                        result.artifact_digest_at_execution.clone(),
                        result
                            .plan
                            .binding
                            .as_ref()
                            .and_then(|binding| binding.input_digests().first().cloned()),
                    )
                })
                .unwrap_or((None, None));
            let source = DiagnosticSource::from_digests(
                Some(module_name.as_str()),
                source_execution_digest.as_deref(),
                source_bound_digest.as_deref(),
            );
            let canonical = &export.theorems;
            for (position, row) in report.obligations.iter_mut().enumerate() {
                let theorem = canonical.get(position);
                row.lean_theorem_ref = theorem.map(|theorem| theorem.witness_ref(&module_name));
                row.lean_diagnostics = if transcript_allowed {
                    match (theorem, module_output.as_ref()) {
                        (Some(theorem), Some(output)) => output
                            .theorem_diagnostics_for_source(source, theorem)
                            .into_iter()
                            .map(|diagnostic| diagnostic.message.clone())
                            .collect(),
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                };
            }
            if let Some(module) = report.lean_module.as_mut() {
                module.theorem_failures = if transcript_allowed {
                    module_output
                        .as_ref()
                        .map(|output| {
                            canonical
                                .iter()
                                .filter(|theorem| {
                                    output.has_theorem_failure_for_source(source, theorem)
                                })
                                .map(|theorem| theorem.witness_ref(&module_name))
                                .collect()
                        })
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
            }
        }
        Some(MappingValidation::Invalid) => {
            for row in &mut report.obligations {
                row.lean_theorem_ref = None;
                row.lean_diagnostics.clear();
            }
            if let Some(module) = report.lean_module.as_mut() {
                module.theorem_failures.clear();
            }
        }
        Some(MappingValidation::NotApplicable) | None => {}
    }

    let (module_check, lean_certificates) = {
        let evaluation = report.evaluate_with_mapping(construction_mapping);
        let module_check = report
            .lean_module
            .is_some()
            .then(|| evaluation.module_check.0.clone());
        let lean_certificates: Vec<Option<Certificate>> = evaluation
            .rows
            .iter()
            .map(|row| match &row.lean_check {
                SlotCheck::Certified(certificate) => Some(certificate.clone()),
                _ => None,
            })
            .collect();
        (module_check, lean_certificates)
    };
    if let Some(check) = module_check
        && let Some(module) = report.lean_module.as_mut()
    {
        module.certificate = certificate_from_check(check, module.artifact_path.clone());
    }
    for (row, certificate) in report.obligations.iter_mut().zip(lean_certificates) {
        row.lean_certificate = certificate;
    }
    report
}

/// Aggregate verification report for a bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub bundle_name: String,
    pub root: String,
    pub obligations: Vec<ObligationReport>,
    pub lean_module: Option<ModuleReport>,
    /// Preflight, duplicate-plan and module-global refusals in original plan
    /// order, independent of per-row failure details.
    pub additional_failures: Vec<BackendFailure>,
}

fn module_trusted_success(
    result: Option<&ExecutionResult>,
    parsed_output: &OnceCell<Option<LeanOutput>>,
) -> bool {
    match result {
        Some(result) if result.plan.kind == CommandKind::Lean => parsed_output
            .get_or_init(|| parse_current_lean_output(result))
            .as_ref()
            .is_some_and(|parsed| lean_trusted_success(result, parsed)),
        _ => false,
    }
}

enum MappingValidation {
    NotApplicable,
    Valid(crate::LeanExport),
    Invalid,
}

impl MappingValidation {
    fn is_invalid(&self) -> bool {
        matches!(self, Self::Invalid)
    }

    fn theorems(&self) -> Option<&[LeanTheorem]> {
        match self {
            Self::Valid(export) => Some(export.theorems.as_slice()),
            Self::NotApplicable | Self::Invalid => None,
        }
    }
}

struct ModuleEvaluation<'a> {
    report: &'a VerificationReport,
    module: Option<&'a ModuleReport>,
    result: Option<&'a ExecutionResult>,
    parsed_output: OnceCell<Option<LeanOutput>>,
    trusted_success: OnceCell<bool>,
    binding_validation: Option<Result<String, String>>,
    mapping: OnceCell<MappingValidation>,
    base_check: (SlotCheck, LeanOrigin),
}

impl<'a> ModuleEvaluation<'a> {
    fn new(report: &'a VerificationReport) -> Self {
        Self::build(report, None)
    }

    fn with_mapping(report: &'a VerificationReport, mapping: MappingValidation) -> Self {
        Self::build(report, Some(mapping))
    }

    fn build(report: &'a VerificationReport, precomputed: Option<MappingValidation>) -> Self {
        let module = report.lean_module.as_ref();
        let result = module.and_then(|module| module.result.as_ref());
        let parsed_output = OnceCell::new();
        let trusted_success = OnceCell::new();
        let binding_validation = module.zip(result).map(|(module, result)| {
            validate_module_binding(
                result,
                Some(module.module_name.as_str()),
                module.artifact_path.as_deref(),
                module.source_digest.as_deref(),
                module.export_failure.as_deref(),
            )
        });
        let base_check = match (module, result) {
            (Some(module), Some(result)) => {
                let expected = report
                    .obligations
                    .iter()
                    .map(|row| row.obligation.digest())
                    .collect::<Result<Vec<_>, _>>();
                module_check_core_with_trust(
                    Some(result),
                    expected,
                    Some(module.module_name.as_str()),
                    module.artifact_path.clone(),
                    module.source_digest.as_deref(),
                    module.export_failure.as_deref(),
                    || {
                        *trusted_success
                            .get_or_init(|| module_trusted_success(Some(result), &parsed_output))
                    },
                )
            }
            _ => (SlotCheck::Absent, LeanOrigin::None),
        };
        let mapping = OnceCell::new();
        if let Some(precomputed) = precomputed {
            let _ = mapping.set(precomputed);
        }
        Self {
            report,
            module,
            result,
            parsed_output,
            trusted_success,
            binding_validation,
            mapping,
            base_check,
        }
    }

    fn parsed_output(&self) -> &Option<LeanOutput> {
        self.parsed_output
            .get_or_init(|| self.result.and_then(parse_current_lean_output))
    }

    fn diagnostic_source(&self) -> DiagnosticSource<'a> {
        DiagnosticSource::from_result(
            self.module.map(|module| module.module_name.as_str()),
            self.result,
        )
    }

    fn trusted_success(&self) -> bool {
        *self
            .trusted_success
            .get_or_init(|| module_trusted_success(self.result, &self.parsed_output))
    }

    fn mapping(&self) -> &MappingValidation {
        self.mapping.get_or_init(|| match self.module {
            Some(module) => self.report.validate_theorem_mapping(module, self.result),
            None => MappingValidation::NotApplicable,
        })
    }

    fn mapping_refusal_active(&self) -> bool {
        if self.result.is_none() {
            return false;
        }
        let (check, _) = &self.base_check;
        if is_failed_check(check) || !matches!(check, SlotCheck::Certified(_) | SlotCheck::DryRun) {
            return false;
        }
        self.mapping().is_invalid()
    }

    fn check_with_mapping(&self) -> ((SlotCheck, LeanOrigin), bool) {
        let Some(module) = self.module else {
            return ((SlotCheck::Absent, LeanOrigin::None), false);
        };
        let stored_failure = |reason: &str| {
            if reason == "unbound" {
                (SlotCheck::Unbound, LeanOrigin::StoredRefusal)
            } else {
                (
                    SlotCheck::WrongSlot(reason.to_string()),
                    LeanOrigin::StoredRefusal,
                )
            }
        };
        if self.result.is_some() {
            let (check, origin) = self.base_check.clone();
            if is_failed_check(&check) {
                return ((check, origin), false);
            }
            let mapping_refusal_active = self.mapping_refusal_active();
            if mapping_refusal_active {
                return (
                    (
                        SlotCheck::WrongSlot("theorem mapping".into()),
                        LeanOrigin::ModuleIdentity,
                    ),
                    true,
                );
            }
            if let Some(reason) = &module.module_failure {
                return (stored_failure(reason), false);
            }
            return ((check, origin), false);
        }
        if let Some(reason) = &module.module_failure {
            return (stored_failure(reason), false);
        }
        ((SlotCheck::Absent, LeanOrigin::None), false)
    }
}

struct RowEvaluation<'a> {
    position: usize,
    row: &'a ObligationReport,
    smt_check: SlotCheck,
    kani_check: SlotCheck,
    contextual_lean_check: SlotCheck,
    contextual_lean_origin: LeanOrigin,
    lean_check: SlotCheck,
    smt_effective: SlotCheck,
    kani_effective: SlotCheck,
    lean_effective: SlotCheck,
    outcome: RowOutcome,
}

struct ReportEvaluation<'a> {
    report: &'a VerificationReport,
    module: ModuleEvaluation<'a>,
    module_check: (SlotCheck, LeanOrigin),
    rows: Vec<RowEvaluation<'a>>,
    executed_count: usize,
    success_count: usize,
    failure_count: usize,
    unrun_count: usize,
}

impl ReportEvaluation<'_> {
    fn is_success(&self) -> bool {
        let module_failed = matches!(
            &self.module_check.0,
            SlotCheck::WrongSlot(_) | SlotCheck::Unbound | SlotCheck::Failed | SlotCheck::Untrusted
        );
        self.success_count >= 1
            && self.failure_count == 0
            && self.unrun_count == 0
            && self.report.additional_failures.is_empty()
            && !module_failed
    }

    fn failed_backend_details(&self) -> Vec<BackendFailure> {
        struct Entry {
            origin: FailureOrigin,
            failure: BackendFailure,
        }
        let mut entries: Vec<Entry> = Vec::new();
        for row_eval in &self.rows {
            let obligation = row_eval.row;
            if let Some(reason) = failure_reason(&row_eval.smt_check) {
                entries.push(Entry {
                    origin: FailureOrigin::RowSmt(obligation.obligation_id),
                    failure: BackendFailure {
                        backend: "smt",
                        obligation_id: Some(obligation.obligation_id),
                        name: obligation.obligation_name.clone(),
                        reason,
                    },
                });
            }
            if let Some(reason) = failure_reason(&row_eval.kani_check) {
                entries.push(Entry {
                    origin: FailureOrigin::RowKani(obligation.obligation_id),
                    failure: BackendFailure {
                        backend: "kani",
                        obligation_id: Some(obligation.obligation_id),
                        name: obligation.obligation_name.clone(),
                        reason,
                    },
                });
            }
            if let Some(reason) = failure_reason(&row_eval.contextual_lean_check) {
                entries.push(Entry {
                    origin: FailureOrigin::RowLean(
                        obligation.obligation_id,
                        row_eval.contextual_lean_origin,
                    ),
                    failure: BackendFailure {
                        backend: "lean",
                        obligation_id: Some(obligation.obligation_id),
                        name: obligation.obligation_name.clone(),
                        reason,
                    },
                });
            }
        }
        for (index, failure) in self.report.additional_failures.iter().enumerate() {
            entries.push(Entry {
                origin: FailureOrigin::Additional(index),
                failure: failure.clone(),
            });
        }
        if let Some(module) = self.module.module {
            let (module_check, module_origin) = &self.module_check;
            if let Some(reason) = failure_reason(module_check) {
                let dedup = *module_origin != LeanOrigin::ModuleStatementGlobal
                    && entries.iter().any(|entry| {
                        matches!(
                            &entry.origin,
                            FailureOrigin::RowLean(_, origin) if *origin == *module_origin
                        )
                    });
                if !dedup {
                    entries.push(Entry {
                        origin: FailureOrigin::Module(*module_origin),
                        failure: BackendFailure {
                            backend: "lean",
                            obligation_id: None,
                            name: module.module_name.clone(),
                            reason,
                        },
                    });
                }
            }
            if self.module.result.is_some()
                && let Some(stored) = &module.module_failure
                && *module_origin != LeanOrigin::StoredRefusal
            {
                entries.push(Entry {
                    origin: FailureOrigin::Module(LeanOrigin::StoredRefusal),
                    failure: BackendFailure {
                        backend: "lean",
                        obligation_id: None,
                        name: module.module_name.clone(),
                        reason: stored.clone(),
                    },
                });
            }
        }
        entries.into_iter().map(|entry| entry.failure).collect()
    }

    fn module_diagnostics(&self) -> Vec<String> {
        self.module
            .parsed_output()
            .as_ref()
            .map(|output| {
                output
                    .diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic.message.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn row_diagnostics(&self, row_eval: &RowEvaluation<'_>) -> Vec<String> {
        if self.module.module.is_none() {
            return row_eval.row.lean_diagnostics.clone();
        }
        let Some(result) = self.module.result else {
            return Vec::new();
        };
        if !transcript_attribution_allowed(Some(result)) {
            return Vec::new();
        }
        let mapping = self.module.mapping();
        if mapping.is_invalid() {
            return Vec::new();
        }
        let Some(output) = self.module.parsed_output().as_ref() else {
            return Vec::new();
        };
        let Some(theorems) = mapping.theorems() else {
            return Vec::new();
        };
        let source = self.module.diagnostic_source();
        theorems
            .get(row_eval.position)
            .map(|theorem| {
                output
                    .theorem_diagnostics_for_source(source, theorem)
                    .into_iter()
                    .map(|diagnostic| diagnostic.message.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn module_theorem_failures(&self) -> Vec<String> {
        let Some(module) = self.module.module else {
            return Vec::new();
        };
        let Some(result) = self.module.result else {
            return Vec::new();
        };
        if !transcript_attribution_allowed(Some(result)) {
            return Vec::new();
        }
        let mapping = self.module.mapping();
        if mapping.is_invalid() {
            return Vec::new();
        }
        let Some(output) = self.module.parsed_output().as_ref() else {
            return Vec::new();
        };
        let Some(theorems) = mapping.theorems() else {
            return Vec::new();
        };
        let source = self.module.diagnostic_source();
        theorems
            .iter()
            .filter(|theorem| output.has_theorem_failure_for_source(source, theorem))
            .map(|theorem| theorem.witness_ref(&module.module_name))
            .collect()
    }

    fn row_theorem_ref(&self, row_eval: &RowEvaluation<'_>) -> Option<String> {
        let Some(module) = self.module.module else {
            return row_eval.row.lean_theorem_ref.clone();
        };
        match self.module.mapping() {
            MappingValidation::Valid(export) => export
                .theorems
                .get(row_eval.position)
                .map(|theorem| theorem.witness_ref(&module.module_name)),
            MappingValidation::Invalid | MappingValidation::NotApplicable => None,
        }
    }

    fn unrepresented_global_refusals(&self) -> Vec<BackendFailure> {
        let mut refusals: Vec<BackendFailure> = self
            .report
            .additional_failures
            .iter()
            .filter(|failure| match failure.obligation_id {
                None => true,
                Some(id) => {
                    !matches!(failure.backend, "smt" | "kani" | "lean")
                        || !self
                            .report
                            .obligations
                            .iter()
                            .any(|row| row.obligation_id == id)
                }
            })
            .cloned()
            .collect();
        if let Some(module) = self.module.module {
            let (_, module_origin) = &self.module_check;
            if self.module.result.is_some()
                && let Some(stored) = &module.module_failure
                && *module_origin != LeanOrigin::StoredRefusal
            {
                refusals.push(BackendFailure {
                    backend: "lean",
                    obligation_id: None,
                    name: module.module_name.clone(),
                    reason: stored.clone(),
                });
            }
        }
        refusals
    }
}

impl VerificationReport {
    pub fn obligation_count(&self) -> usize {
        self.obligations.len()
    }

    fn validate_theorem_mapping(
        &self,
        module: &ModuleReport,
        result: Option<&ExecutionResult>,
    ) -> MappingValidation {
        self.validate_theorem_mapping_with_row_refs(module, result, true)
    }

    fn validate_theorem_mapping_with_row_refs(
        &self,
        module: &ModuleReport,
        result: Option<&ExecutionResult>,
        check_row_refs: bool,
    ) -> MappingValidation {
        let binding_anchor = if let Some(result) = result {
            if result.rejection_reason().is_some() {
                return MappingValidation::Invalid;
            }
            // Anchor to the original observed plan, not a transplanted
            // public plan/binding. `for_requested_plan` rejects a public plan
            // that differs from the receipt's original plan.
            if result
                .clone()
                .for_requested_plan(&result.plan)
                .rejection_reason()
                .is_some()
            {
                return MappingValidation::Invalid;
            }
            if result.plan.kind != CommandKind::Lean {
                return MappingValidation::Invalid;
            }
            let Some(binding) = &result.plan.binding else {
                return MappingValidation::Invalid;
            };
            if binding.backend() != CommandKind::Lean
                || binding.module() != Some(module.module_name.as_str())
            {
                return MappingValidation::Invalid;
            }
            Some(binding)
        } else {
            None
        };
        if result.is_some_and(|result| {
            !result.is_observed()
                && result.status != ExecutionStatus::DryRun
                && result.artifact_digest_at_execution.is_none()
        }) {
            return MappingValidation::Invalid;
        }
        let mut bundle = ObligationBundle::new(
            "theorem-mapping",
            crate::Origin::new("karpal-verify", "theorem mapping"),
        );
        for row in &self.obligations {
            bundle.push(row.obligation.clone());
        }
        let Ok(export) = crate::export_lean_bundle_structured(&module.module_name, &bundle) else {
            return MappingValidation::Invalid;
        };
        let mut digests = Vec::with_capacity(self.obligations.len());
        for row in &self.obligations {
            let Ok(digest) = row.obligation.digest() else {
                return MappingValidation::Invalid;
            };
            digests.push(digest);
        }
        let source_digest = sha256_hex(export.source.as_bytes());
        if module.source_digest.as_deref() != Some(source_digest.as_str()) {
            return MappingValidation::Invalid;
        }
        if let Some(actual) =
            result.and_then(|result| result.artifact_digest_at_execution.as_deref())
            && actual != source_digest.as_str()
        {
            return MappingValidation::Invalid;
        }
        if let Some(binding) = binding_anchor {
            if binding.statement_digests() != digests.as_slice() {
                return MappingValidation::Invalid;
            }
            if binding.input_digests().first().map(String::as_str) != Some(source_digest.as_str()) {
                return MappingValidation::Invalid;
            }
        }
        if module.theorems != export.theorems {
            return MappingValidation::Invalid;
        }
        let expected_refs = export
            .theorems
            .iter()
            .map(|theorem| theorem.witness_ref(&module.module_name))
            .collect::<Vec<_>>();
        if module.theorem_refs != expected_refs {
            return MappingValidation::Invalid;
        }
        for (position, row) in self.obligations.iter().enumerate() {
            let Some(theorem) = export.theorems.get(position) else {
                return MappingValidation::Invalid;
            };
            if row.obligation_id != position
                || row.obligation_name != theorem.obligation_name
                || (check_row_refs
                    && row.lean_theorem_ref.as_deref()
                        != Some(theorem.witness_ref(&module.module_name).as_str()))
            {
                return MappingValidation::Invalid;
            }
        }
        MappingValidation::Valid(export)
    }

    fn row_lean_refusal(&self, row: &ObligationReport) -> Option<String> {
        self.additional_failures
            .iter()
            .find(|failure| {
                failure.backend == "lean" && failure.obligation_id == Some(row.obligation_id)
            })
            .map(|failure| failure.reason.clone())
    }

    fn find_row_position(&self, row: &ObligationReport) -> Option<usize> {
        for (index, current) in self.obligations.iter().enumerate() {
            if std::ptr::eq(current, row) {
                return Some(index);
            }
        }
        let mut matches = self
            .obligations
            .iter()
            .enumerate()
            .filter(|(_, current)| *current == row);
        let (index, _) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        Some(index)
    }

    fn row_additional_reasons(&self, row: &ObligationReport, backend: &str) -> Vec<String> {
        let mut reasons = Vec::new();
        for failure in &self.additional_failures {
            if failure.backend == backend
                && failure.obligation_id == Some(row.obligation_id)
                && !reasons.contains(&failure.reason)
            {
                reasons.push(failure.reason.clone());
            }
        }
        reasons
    }

    fn module_row_baseline_in(
        &self,
        module_eval: &ModuleEvaluation<'_>,
        row: &ObligationReport,
        position: Option<usize>,
    ) -> (SlotCheck, LeanOrigin) {
        let Some(module) = module_eval.module else {
            return (SlotCheck::Absent, LeanOrigin::None);
        };
        let Some(result) = module_eval.result else {
            return (SlotCheck::Absent, LeanOrigin::None);
        };
        match checking_evidence_status(result) {
            CheckingEvidence::DryRun => {
                return if module.module_failure.is_some() {
                    (SlotCheck::Absent, LeanOrigin::None)
                } else {
                    (SlotCheck::DryRun, LeanOrigin::None)
                };
            }
            CheckingEvidence::Proceed => {}
            CheckingEvidence::WrongSlot(reason) => {
                return (SlotCheck::WrongSlot(reason), LeanOrigin::ResultShared);
            }
            CheckingEvidence::Unbound => return (SlotCheck::Unbound, LeanOrigin::ResultShared),
        }
        if result.plan.kind != CommandKind::Lean {
            return (
                SlotCheck::WrongSlot("kind".into()),
                LeanOrigin::ResultShared,
            );
        }
        let Some(binding) = &result.plan.binding else {
            return (SlotCheck::Unbound, LeanOrigin::ResultShared);
        };
        if binding.backend() != CommandKind::Lean {
            return (
                SlotCheck::WrongSlot("kind".into()),
                LeanOrigin::ResultShared,
            );
        }
        if binding.position().is_some() || result.plan.obligation_id.is_some() {
            return (
                SlotCheck::WrongSlot("position".into()),
                LeanOrigin::ResultShared,
            );
        }
        if let Some(Err(reason)) = &module_eval.binding_validation {
            return (
                SlotCheck::WrongSlot(reason.clone()),
                LeanOrigin::ModuleIdentity,
            );
        }
        let Some(position) = position else {
            return (
                SlotCheck::WrongSlot("position".into()),
                LeanOrigin::RowStatement,
            );
        };
        match certificate_for_row_with_trust(
            result,
            position,
            &row.obligation,
            module_eval.trusted_success(),
        ) {
            Err(crate::TrustError::Mismatch { .. }) => (
                SlotCheck::WrongSlot("statement".into()),
                LeanOrigin::RowStatement,
            ),
            Err(crate::TrustError::ArtifactMismatch { .. }) => (
                SlotCheck::WrongSlot("artifact".into()),
                LeanOrigin::ResultShared,
            ),
            Err(crate::TrustError::Invalid(error)) => (
                SlotCheck::WrongSlot(format!("invalid: {error}")),
                LeanOrigin::RowStatement,
            ),
            Err(crate::TrustError::Unbound) => (SlotCheck::Unbound, LeanOrigin::ResultShared),
            Err(crate::TrustError::Rejected { reason }) => {
                (SlotCheck::WrongSlot(reason), LeanOrigin::ResultShared)
            }
            Err(crate::TrustError::Unobserved) => (
                SlotCheck::WrongSlot("unobserved".into()),
                LeanOrigin::ResultShared,
            ),
            Err(crate::TrustError::ExecutionChanged) => (
                SlotCheck::WrongSlot("execution changed".into()),
                LeanOrigin::ResultShared,
            ),
            Err(crate::TrustError::NotChecking) => (
                SlotCheck::WrongSlot("not checking".into()),
                LeanOrigin::ResultShared,
            ),
            Ok(certificate) => {
                if result.status == ExecutionStatus::Failure {
                    return (SlotCheck::Failed, LeanOrigin::ResultShared);
                }
                match certificate {
                    Some(certificate) => {
                        let mapping_invalid = module_eval.mapping_refusal_active();
                        if row.obligation_id != position {
                            if mapping_invalid {
                                return (
                                    SlotCheck::WrongSlot("theorem mapping".into()),
                                    LeanOrigin::ModuleIdentity,
                                );
                            }
                            return (
                                SlotCheck::WrongSlot("position".into()),
                                LeanOrigin::RowStatement,
                            );
                        }
                        if mapping_invalid {
                            return (
                                SlotCheck::WrongSlot("theorem mapping".into()),
                                LeanOrigin::ModuleIdentity,
                            );
                        }
                        if module.module_failure.is_some() {
                            (SlotCheck::Absent, LeanOrigin::None)
                        } else {
                            (SlotCheck::Certified(certificate), LeanOrigin::None)
                        }
                    }
                    None => (SlotCheck::Untrusted, LeanOrigin::ResultShared),
                }
            }
        }
    }

    fn contextual_lean_check_in(
        &self,
        module_eval: &ModuleEvaluation<'_>,
        row: &ObligationReport,
    ) -> (SlotCheck, LeanOrigin) {
        let position = self.find_row_position(row);
        let (base, origin) = self.module_row_baseline_in(module_eval, row, position);
        if let Some(reason) = failure_reason(&base)
            && matches!(
                reason.as_str(),
                "execution changed"
                    | "unobserved"
                    | "not checking"
                    | "unbound"
                    | "foreign plan"
                    | "status"
                    | "kind"
                    | "position"
            )
        {
            return (base, origin);
        }
        let Some(metadata) = &row.lean_certificate else {
            if matches!(base, SlotCheck::DryRun) && module_eval.mapping_refusal_active() {
                return (
                    SlotCheck::WrongSlot("theorem mapping".into()),
                    LeanOrigin::ModuleIdentity,
                );
            }
            return (base, origin);
        };
        if let Err(reason) = metadata_subject_check(metadata, row) {
            return (SlotCheck::WrongSlot(reason), LeanOrigin::MetadataStatement);
        }
        if matches!(base, SlotCheck::DryRun) && module_eval.mapping_refusal_active() {
            return (
                SlotCheck::WrongSlot("theorem mapping".into()),
                LeanOrigin::ModuleIdentity,
            );
        }
        if is_failed_check(&base) {
            return (base, origin);
        }
        match (&base, position) {
            (SlotCheck::DryRun, Some(position)) => {
                let Some(module) = module_eval.module else {
                    return (
                        SlotCheck::WrongSlot("bare certificate".into()),
                        LeanOrigin::BareMetadata,
                    );
                };
                let Some(result) = module_eval.result else {
                    return (
                        SlotCheck::WrongSlot("bare certificate".into()),
                        LeanOrigin::BareMetadata,
                    );
                };
                if let Some(Err(reason)) = &module_eval.binding_validation {
                    return (
                        SlotCheck::WrongSlot(reason.clone()),
                        LeanOrigin::ModuleIdentity,
                    );
                }
                let theorem = module_eval
                    .mapping()
                    .theorems()
                    .and_then(|theorems| theorems.get(position));
                if dry_metadata_matches(module, result, position, metadata, theorem) {
                    (SlotCheck::DryRun, LeanOrigin::None)
                } else {
                    (
                        SlotCheck::WrongSlot("bare certificate".into()),
                        LeanOrigin::BareMetadata,
                    )
                }
            }
            (SlotCheck::Certified(base_certificate), _) => {
                if base_certificate == metadata {
                    (SlotCheck::Certified(base_certificate.clone()), origin)
                } else {
                    (
                        SlotCheck::WrongSlot("bare certificate".into()),
                        LeanOrigin::BareMetadata,
                    )
                }
            }
            _ => (
                SlotCheck::WrongSlot("bare certificate".into()),
                LeanOrigin::BareMetadata,
            ),
        }
    }

    fn lean_check_with_origin(&self, row: &ObligationReport) -> (SlotCheck, LeanOrigin) {
        let module_eval = ModuleEvaluation::new(self);
        let (check, origin) = self.contextual_lean_check_in(&module_eval, row);
        if !is_failed_check(&check)
            && let Some(reason) = self.row_lean_refusal(row)
        {
            return (SlotCheck::WrongSlot(reason), LeanOrigin::PlanRefusal);
        }
        (check, origin)
    }

    /// Contextual Lean check for a row: the current module result, complete
    /// ordered subject prefix and explicit row position. Detached metadata
    /// never certifies on its own.
    pub fn lean_check_for(&self, obligation: &ObligationReport) -> SlotCheck {
        self.lean_check_with_origin(obligation).0
    }

    fn evaluate(&self) -> ReportEvaluation<'_> {
        self.evaluate_with_module(ModuleEvaluation::new(self))
    }

    fn evaluate_with_mapping(&self, mapping: Option<MappingValidation>) -> ReportEvaluation<'_> {
        let module = match mapping {
            Some(mapping) => ModuleEvaluation::with_mapping(self, mapping),
            None => ModuleEvaluation::new(self),
        };
        self.evaluate_with_module(module)
    }

    fn evaluate_with_module<'a>(&'a self, module: ModuleEvaluation<'a>) -> ReportEvaluation<'a> {
        let mut rows = Vec::with_capacity(self.obligations.len());
        let mut executed_count = 0usize;
        let mut success_count = 0usize;
        let mut failure_count = 0usize;
        let mut unrun_count = 0usize;
        for (position, row) in self.obligations.iter().enumerate() {
            let smt_check = row.smt_check();
            let kani_check = row.kani_check();
            let (contextual_lean_check, contextual_lean_origin) =
                self.contextual_lean_check_in(&module, row);
            let (lean_check, _) = if !is_failed_check(&contextual_lean_check)
                && let Some(reason) = self.row_lean_refusal(row)
            {
                (SlotCheck::WrongSlot(reason), LeanOrigin::PlanRefusal)
            } else {
                (contextual_lean_check.clone(), contextual_lean_origin)
            };
            let extra_row_failure = self
                .additional_failures
                .iter()
                .any(|failure| failure.obligation_id == Some(row.obligation_id));
            let smt_effective =
                effective_slot_check(&smt_check, &self.row_additional_reasons(row, "smt"));
            let kani_effective =
                effective_slot_check(&kani_check, &self.row_additional_reasons(row, "kani"));
            let lean_effective =
                effective_slot_check(&lean_check, &self.row_additional_reasons(row, "lean"));
            let outcome = row_outcome_from_checks(
                &smt_check,
                &kani_check,
                &lean_check,
                row.result.as_ref(),
                row.kani_result.as_ref(),
                extra_row_failure,
            );
            if outcome.is_executed() {
                executed_count += 1;
            }
            match outcome {
                RowOutcome::Certified => success_count += 1,
                RowOutcome::Failed => failure_count += 1,
                RowOutcome::DryRun | RowOutcome::Unrun => unrun_count += 1,
            }
            rows.push(RowEvaluation {
                position,
                row,
                smt_check,
                kani_check,
                contextual_lean_check,
                contextual_lean_origin,
                lean_check,
                smt_effective,
                kani_effective,
                lean_effective,
                outcome,
            });
        }
        let (module_check, _) = module.check_with_mapping();
        ReportEvaluation {
            report: self,
            module,
            module_check,
            rows,
            executed_count,
            success_count,
            failure_count,
            unrun_count,
        }
    }

    pub fn executed_count(&self) -> usize {
        self.evaluate().executed_count
    }

    pub fn success_count(&self) -> usize {
        self.evaluate().success_count
    }

    pub fn failure_count(&self) -> usize {
        self.evaluate().failure_count
    }

    pub fn unrun_count(&self) -> usize {
        self.evaluate().unrun_count
    }

    /// Every failed backend slot in report order (SMT, Kani, Lean per row),
    /// then stored additional refusals in original plan order, then the
    /// independent module failure unless a Lean row already represents the
    /// same originating module failure.
    pub fn failed_backend_details(&self) -> Vec<BackendFailure> {
        self.evaluate().failed_backend_details()
    }

    /// List every failed backend in report order.
    pub fn failed_backends(&self) -> Vec<String> {
        self.failed_backend_details()
            .into_iter()
            .map(|failure| format!("{}:{}", failure.backend, failure.name))
            .collect()
    }

    /// Check the Lean module slot against the report's ordered obligations.
    pub fn module_check(&self) -> SlotCheck {
        ModuleEvaluation::new(self).check_with_mapping().0.0
    }

    /// An aggregate success requires at least one certified row, no failed or
    /// unrun rows, no additional refusals and no independent module failure.
    pub fn is_success(&self) -> bool {
        self.evaluate().is_success()
    }

    #[cfg(feature = "std")]
    pub fn to_json(&self) -> String {
        fn render_certificate_json(certificate: &Certificate) -> String {
            format!(
                "{{\"backend\":\"{}\",\"witness_ref\":\"{}\"}}",
                crate::json::escape_string(certificate.backend),
                crate::json::escape_string(&certificate.witness_ref)
            )
        }
        fn certificate_json(check: &SlotCheck) -> String {
            match check {
                SlotCheck::Certified(certificate) => render_certificate_json(certificate),
                _ => "null".into(),
            }
        }

        let evaluation = self.evaluate();
        let module_check = &evaluation.module_check.0;
        let module_element = match &self.lean_module {
            Some(module) => render_backend_json(
                module.result.as_ref(),
                module_check,
                Some(&module.module_name),
            ),
            None => render_backend_json(None, module_check, None),
        };
        let module_reason = failure_reason(module_check)
            .map(|reason| format!("\"{}\"", crate::json::escape_string(&reason)))
            .unwrap_or_else(|| "null".into());
        let module_outcome = check_outcome(module_check, evaluation.module.result);

        let mut out = String::new();
        let _ = write!(
            out,
            "{{\"schema_version\":\"{}\",\"bundle_name\":\"{}\",\"root\":\"{}\",\"success_count\":{},\"failure_count\":{},\"unrun_count\":{},\"executed_count\":{},\"is_success\":{},\"obligations\":[",
            VERIFICATION_REPORT_SCHEMA_VERSION,
            crate::json::escape_string(&self.bundle_name),
            crate::json::escape_string(&self.root),
            evaluation.success_count,
            evaluation.failure_count,
            evaluation.unrun_count,
            evaluation.executed_count,
            evaluation.is_success()
        );

        for (idx, row_eval) in evaluation.rows.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let obligation = row_eval.row;
            let diagnostics = evaluation.row_diagnostics(row_eval);
            let theorem_ref = evaluation.row_theorem_ref(row_eval);
            let _ = write!(
                out,
                "{{\"id\":{},\"name\":\"{}\",\"summary\":\"{}\",\"status\":\"{}\",\"outcome\":\"{}\",\"artifact_path\":{},\"lean_theorem_ref\":{},\"lean_diagnostic_count\":{},\"lean_diagnostics\":{},\"certificate\":{},\"kani_certificate\":{},\"lean_certificate\":{},\"smt\":{},\"kani\":{},\"lean\":{}}}",
                obligation.obligation_id,
                crate::json::escape_string(&obligation.obligation_name),
                crate::json::escape_string(&obligation.summary),
                obligation
                    .status()
                    .map(|s| format!("{s:?}"))
                    .unwrap_or_else(|| "None".into()),
                row_eval.outcome.as_str(),
                obligation
                    .artifact_path
                    .as_ref()
                    .map(|p| format!("\"{}\"", crate::json::escape_string(p)))
                    .unwrap_or_else(|| "null".into()),
                theorem_ref
                    .as_ref()
                    .map(|r| format!("\"{}\"", crate::json::escape_string(r)))
                    .unwrap_or_else(|| "null".into()),
                diagnostics.len(),
                render_string_array_json(&diagnostics),
                certificate_json(&row_eval.smt_effective),
                certificate_json(&row_eval.kani_effective),
                certificate_json(&row_eval.lean_effective),
                render_backend_json(obligation.result.as_ref(), &row_eval.smt_effective, None),
                render_backend_json(
                    obligation.kani_result.as_ref(),
                    &row_eval.kani_effective,
                    None
                ),
                render_backend_json(evaluation.module.result, &row_eval.lean_effective, None)
            );
        }
        out.push(']');
        let _ = write!(out, ",\"lean\":{}", module_element);
        if let Some(module) = &self.lean_module {
            let diagnostics = evaluation.module_diagnostics();
            let theorem_failures = evaluation.module_theorem_failures();
            let _ = write!(
                out,
                ",\"lean_module\":{{\"module_name\":\"{}\",\"name\":\"{}\",\"status\":\"{}\",\"outcome\":\"{}\",\"reason\":{},\"theorem_count\":{},\"import_count\":{},\"alias_count\":{},\"diagnostic_count\":{},\"diagnostics\":{},\"lean_diagnostics\":{},\"theorem_failure_count\":{},\"theorem_failures\":{},\"certificate\":{}}}",
                crate::json::escape_string(&module.module_name),
                crate::json::escape_string(&module.module_name),
                module
                    .status()
                    .map(|s| format!("{s:?}"))
                    .unwrap_or_else(|| "None".into()),
                module_outcome,
                module_reason,
                module.theorem_refs.len(),
                module.prelude_imports.len(),
                module.prelude_aliases.len(),
                diagnostics.len(),
                render_string_array_json(&diagnostics),
                render_string_array_json(&diagnostics),
                theorem_failures.len(),
                render_string_array_json(&theorem_failures),
                certificate_json(module_check)
            );
        }
        let failure_entries = evaluation
            .failed_backend_details()
            .into_iter()
            .map(|failure| {
                format!(
                    "{{\"backend\":\"{}\",\"obligation_id\":{},\"name\":\"{}\",\"reason\":\"{}\"}}",
                    crate::json::escape_string(failure.backend),
                    failure
                        .obligation_id
                        .map(|id| id.to_string())
                        .unwrap_or_else(|| "null".into()),
                    crate::json::escape_string(&failure.name),
                    crate::json::escape_string(&failure.reason)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let _ = write!(out, ",\"failed_backend_details\":[{}]", failure_entries);
        out.push('}');
        out
    }

    #[cfg(feature = "std")]
    pub fn to_markdown(&self) -> String {
        let evaluation = self.evaluate();
        let module_check = &evaluation.module_check.0;
        let mut out = String::new();
        let _ = writeln!(out, "# Verification Report");
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "- Schema version: `{}`",
            VERIFICATION_REPORT_SCHEMA_VERSION
        );
        let _ = writeln!(out, "- Bundle: {}", markdown_escape_text(&self.bundle_name));
        let _ = writeln!(out, "- Root: {}", markdown_escape_text(&self.root));
        let _ = writeln!(out, "- Successes: {}", evaluation.success_count);
        let _ = writeln!(out, "- Failures: {}", evaluation.failure_count);
        let _ = writeln!(out, "- unrun={}", evaluation.unrun_count);
        let _ = writeln!(out, "- Executed: {}", evaluation.executed_count);
        let _ = writeln!(out, "- is_success={}", evaluation.is_success());
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "| Obligation | Status | Artifact | Lean theorem | Lean diagnostics | SMT certificate | Kani certificate | Lean backend | SMT backend | Kani backend |"
        );
        let _ = writeln!(out, "|---|---|---|---|---|---|---|---|---|---|");
        let lean_result = evaluation.module.result;
        for row_eval in &evaluation.rows {
            let obligation = row_eval.row;
            let diagnostics = evaluation.row_diagnostics(row_eval);
            let theorem_ref = evaluation.row_theorem_ref(row_eval);
            let certificate_backend = |check: &SlotCheck| match check {
                SlotCheck::Certified(certificate) => certificate.backend.to_string(),
                _ => "-".into(),
            };
            let diagnostic_cell = if diagnostics.is_empty() {
                "-".to_string()
            } else {
                markdown_escape_text(&diagnostics.join("; "))
            };
            let status = obligation
                .status()
                .map(|s| format!("{s:?}"))
                .unwrap_or_else(|| "None".into());
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                markdown_escape_text(&obligation.obligation_name),
                markdown_escape_text(&status),
                obligation
                    .artifact_path
                    .as_deref()
                    .map(markdown_escape_text)
                    .unwrap_or_else(|| "-".into()),
                theorem_ref
                    .as_deref()
                    .map(markdown_escape_text)
                    .unwrap_or_else(|| "-".into()),
                diagnostic_cell,
                markdown_escape_text(&certificate_backend(&row_eval.smt_effective)),
                markdown_escape_text(&certificate_backend(&row_eval.kani_effective)),
                markdown_escape_text(&render_backend_markdown(
                    lean_result,
                    &row_eval.lean_effective
                )),
                markdown_escape_text(&render_backend_markdown(
                    obligation.result.as_ref(),
                    &row_eval.smt_effective
                )),
                markdown_escape_text(&render_backend_markdown(
                    obligation.kani_result.as_ref(),
                    &row_eval.kani_effective
                ))
            );
        }
        let module_line = render_backend_markdown(lean_result, module_check);
        let _ = writeln!(out);
        if let Some(module) = &self.lean_module {
            let _ = writeln!(
                out,
                "Lean backend: {} (module={})",
                markdown_escape_text(&module_line),
                markdown_escape_text(&module.module_name)
            );
            let _ = writeln!(out);
            let _ = writeln!(
                out,
                "Lean module: {}",
                markdown_escape_text(&module.module_name)
            );
            let _ = writeln!(out, "Lean theorems: {}", module.theorem_refs.len());
            let _ = writeln!(out, "Lean imports: {}", module.prelude_imports.len());
            let _ = writeln!(out, "Lean aliases: {}", module.prelude_aliases.len());
            let diagnostics = evaluation.module_diagnostics();
            let theorem_failures = evaluation.module_theorem_failures();
            let _ = writeln!(out, "Lean diagnostics: {}", diagnostics.len());
            let _ = writeln!(out, "Lean theorem failures: {}", theorem_failures.len());
            let certificate_witness = match module_check {
                SlotCheck::Certified(certificate) => certificate.witness_ref.clone(),
                _ => "-".into(),
            };
            let _ = writeln!(
                out,
                "Lean certificate: {}",
                markdown_escape_text(&certificate_witness)
            );
        } else {
            let _ = writeln!(out, "Lean backend: {}", markdown_escape_text(&module_line));
        }
        let refusals = evaluation.unrepresented_global_refusals();
        if !refusals.is_empty() {
            let _ = writeln!(out);
            let _ = writeln!(out, "Global refusals:");
            for failure in refusals {
                let obligation = failure
                    .obligation_id
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "none".into());
                let _ = writeln!(
                    out,
                    "- backend={}; obligation={}; name={}; reason={}",
                    markdown_escape_text(failure.backend),
                    obligation,
                    markdown_escape_text(&failure.name),
                    markdown_escape_text(&failure.reason)
                );
            }
        }
        out
    }
}

/// Build a dry-run report without spawning external tools.
pub fn dry_run_report(bundle: &ObligationBundle, artifacts: &ArtifactBatch) -> VerificationReport {
    execute_report(bundle, artifacts, &DryRunner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AlgebraicSignature, ArtifactLayout, LeanConfig, Origin, SmtConfig, Sort,
        dry_run_bundle_artifacts,
    };

    #[test]
    fn dry_run_report_attaches_results_to_all_obligations() {
        let sig = AlgebraicSignature::monoid(Sort::Int, "combine", "e");
        let bundle = ObligationBundle::monoid_in(
            "sum_monoid",
            Origin::new("karpal-core", "Monoid for Sum<i32>"),
            &sig,
        )
        .expect("roles should resolve");
        let layout = ArtifactLayout::new("target/karpal-verify-report-test");
        let artifacts = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        )
        .expect("dry run artifacts should be created");

        let report = dry_run_report(&bundle, &artifacts);
        assert_eq!(report.obligation_count(), 3);
        assert!(
            report
                .obligations
                .iter()
                .all(|entry| entry.status() == Some(ExecutionStatus::DryRun))
        );
        assert_eq!(
            report.lean_module.as_ref().unwrap().status(),
            Some(ExecutionStatus::DryRun)
        );
        assert_eq!(report.lean_module.as_ref().unwrap().theorem_refs.len(), 3);
    }

    #[cfg(unix)]
    fn fixture_dir(label: &str) -> crate::fixture::OwnedFixtureDir {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let base = std::env::temp_dir();
        let pid = std::process::id();
        let start = NEXT.fetch_add(1, Ordering::Relaxed);
        crate::fixture::claim_unique("report", |attempt| {
            let id = start.wrapping_add(attempt);
            base.join(format!("karpal-verify-report-{label}-{pid}-{id}"))
        })
    }

    #[cfg(unix)]
    #[test]
    fn successful_execution_yields_certificates() {
        use std::os::unix::fs::PermissionsExt;
        let sig = AlgebraicSignature::semigroup(Sort::Int, "combine");
        let bundle = ObligationBundle::semigroup_in(
            "sum_semigroup",
            Origin::new("karpal-core", "Semigroup for Sum<i32>"),
            &sig,
        )
        .expect("roles should resolve");
        let fixture = fixture_dir("certificates");
        let layout = ArtifactLayout::new(&fixture);
        let write_tool = |name: &str, body: &str| {
            let path = layout.root.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}"))
                .expect("fixture script should write");
            let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
            permissions.set_mode(0o755);
            std::fs::set_permissions(&path, permissions).expect("chmod");
            path
        };
        let smt_tool = write_tool(
            "smt-tool.sh",
            "case \"$1\" in --version|-version) echo 'tool 1.0'; exit 0;; esac\ncat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
        );
        let lean_stdout =
            r#"{"severity":"warning","message":"unsolved goals in theorem associativity"}"#;
        std::fs::write(layout.root.join("lean-output"), format!("{lean_stdout}\n"))
            .expect("lean fixture output should be written");
        let lean_tool = write_tool(
            "lean-tool.sh",
            "case \"$1\" in --version|-version) echo 'tool 1.0'; exit 0;; esac\ncat \"$1\" >/dev/null || exit $?\ncat \"${0%/*}/lean-output\" || exit $?\nexit 0\n",
        );
        let kani_tool = write_tool(
            "kani-tool.sh",
            "case \"$1\" in --version|-version) echo 'tool 1.0'; exit 0;; esac\ncat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
        );
        let mut artifacts = crate::artifact::write_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::new(smt_tool.to_str().expect("utf8")),
            &LeanConfig::new(lean_tool.to_str().expect("utf8")),
        )
        .expect("artifacts should be written");
        for plan in &mut artifacts.plans {
            if plan.kind == crate::CommandKind::Kani {
                plan.executable = kani_tool.to_str().expect("utf8").to_string();
            }
        }

        let report = execute_report(&bundle, &artifacts, &crate::LocalProcessRunner::new());
        crate::execution::assert_report_execution(
            &report,
            &crate::execution::ReportOracle::fixture_success()
                .require_kani_rows(false)
                .require_lean_module(true)
                .with_lean(
                    crate::execution::LeanExpectation::exact(&format!("{lean_stdout}\n"))
                        .trusted(true),
                ),
            "report successful execution control",
        );
        assert_eq!(report.success_count(), 1);
        assert!(report.obligations[0].certificate.is_some());
        assert_eq!(
            report.obligations[0]
                .certificate
                .as_ref()
                .and_then(|c| c.backend_version.as_deref()),
            Some("tool 1.0")
        );
        assert_eq!(
            report
                .lean_module
                .as_ref()
                .map(|module| module.theorem_refs.len()),
            Some(1)
        );
        assert_eq!(
            report.obligations[0].lean_theorem_ref.as_deref(),
            Some("«KarpalVerify».«associativity»")
        );
        assert_eq!(
            report.obligations[0].lean_diagnostics,
            vec!["unsolved goals in theorem associativity".to_string()]
        );
        assert_eq!(
            report.obligations[0]
                .lean_certificate
                .as_ref()
                .map(|certificate| certificate.backend),
            Some("lean4")
        );
        assert_eq!(
            report
                .lean_module
                .as_ref()
                .and_then(|module| module.certificate.as_ref())
                .map(|certificate| certificate.witness_ref.as_str()),
            Some("KarpalVerify")
        );
        assert_eq!(
            report
                .lean_module
                .as_ref()
                .map(|module| module.theorem_failures.clone()),
            Some(vec!["«KarpalVerify».«associativity»".to_string()])
        );
    }

    #[test]
    fn report_serialization_includes_summary_data() {
        let report = VerificationReport {
            bundle_name: "demo".into(),
            root: "target/demo".into(),
            obligations: vec![ObligationReport {
                obligation_id: 0,
                obligation: crate::Obligation::associativity(
                    "assoc",
                    Origin::new("demo", "Demo"),
                    Sort::Int,
                    "combine",
                ),
                obligation_name: "assoc".into(),
                summary: "demo::assoc [associativity]".into(),
                artifact_path: Some("target/demo/smt/assoc.smt2".into()),
                lean_theorem_ref: None,
                lean_diagnostics: Vec::new(),
                result: None,
                certificate: None,
                kani_result: None,
                kani_certificate: None,
                lean_certificate: None,
            }],
            lean_module: None,
            additional_failures: Vec::new(),
        };

        let json = report.to_json();
        let markdown = report.to_markdown();
        assert!(json.contains("\"schema_version\":\"1\""));
        assert!(json.contains("\"bundle_name\":\"demo\""));
        assert!(markdown.contains("# Verification Report"));
        assert!(markdown.contains("Schema version: `1`"));
        assert!(markdown.contains("| assoc |"));
    }

    #[test]
    fn theorem_mapping_uses_exported_theorem_identity_not_obligation_name() {
        let sig = AlgebraicSignature::semiring(Sort::Int, "add", "mul", "zero", "one");
        let bundle = ObligationBundle::semiring_in(
            "sum_semiring",
            Origin::new("karpal-core", "Semiring for Sum<i32>"),
            &sig,
        )
        .expect("roles should resolve");
        let layout = ArtifactLayout::new("target/karpal-verify-report-test-3");
        let artifacts = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        )
        .expect("dry run artifacts should be created");

        struct TheoremNameRunner;
        impl VerifierRunner for TheoremNameRunner {
            fn run(&self, plan: &crate::InvocationPlan) -> ExecutionResult {
                let lean_stdout = r#"{"severity":"error","message":"unsolved goals in theorem left_distributivity"}"#;
                let stdout = match plan.kind {
                    crate::CommandKind::Lean => lean_stdout.into(),
                    _ => String::new(),
                };
                ExecutionResult::from_fields(ExecutionResultFields {
                    plan: plan.clone(),
                    status: match plan.kind {
                        crate::CommandKind::Smt => ExecutionStatus::Unsat,
                        crate::CommandKind::Lean => ExecutionStatus::Failure,
                        crate::CommandKind::Kani => ExecutionStatus::Success,
                    },
                    lean_output: (plan.kind == crate::CommandKind::Lean)
                        .then(|| crate::parse_lean_output(lean_stdout, "")),
                    stdout,
                    stderr: String::new(),
                    exit_code: Some(1),
                    backend_version: Some("tool 1.0".into()),
                    smt_output: Some(crate::SmtOutput {
                        status: Some(ExecutionStatus::Unsat),
                        statuses: vec![ExecutionStatus::Unsat],
                        error_lines: Vec::new(),
                        model: None,
                        reason_unknown: None,
                        non_response_lines: Vec::new(),
                    }),
                    artifact_digest_at_execution: plan
                        .binding
                        .as_ref()
                        .and_then(|binding| binding.input_digests().first().cloned()),
                    output_truncated: false,
                })
            }
        }

        let report = execute_report(&bundle, &artifacts, &TheoremNameRunner);
        let left_distributivity = report
            .obligations
            .iter()
            .find(|entry| entry.obligation_name == "left_distributivity")
            .expect("left distributivity obligation should be present");
        assert_eq!(
            left_distributivity.lean_diagnostics,
            vec!["unsolved goals in theorem left_distributivity".to_string()]
        );
        assert_eq!(
            report
                .lean_module
                .as_ref()
                .map(|module| module.theorem_failures.clone()),
            Some(vec!["«KarpalVerify».«left_distributivity»".to_string()])
        );
    }

    #[test]
    fn theorem_mapping_can_fall_back_to_exported_line_spans() {
        let sig = AlgebraicSignature::semiring(Sort::Int, "add", "mul", "zero", "one");
        let bundle = ObligationBundle::semiring_in(
            "sum_semiring",
            Origin::new("karpal-core", "Semiring for Sum<i32>"),
            &sig,
        )
        .expect("roles should resolve");
        let layout = ArtifactLayout::new("target/karpal-verify-report-test-4");
        let artifacts = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        )
        .expect("dry run artifacts should be created");

        let failure_line = artifacts
            .lean_export
            .as_ref()
            .and_then(|export| export.theorem_for_obligation("left_distributivity"))
            .map(|theorem| theorem.declaration_start_line)
            .expect("left distributivity theorem span should be present");

        struct LocationRunner {
            failure_line: usize,
        }
        impl VerifierRunner for LocationRunner {
            fn run(&self, plan: &crate::InvocationPlan) -> ExecutionResult {
                let lean_stdout = format!(
                    "lean/KarpalVerify.lean:{}:2: error: type mismatch",
                    self.failure_line
                );
                let stdout = match plan.kind {
                    crate::CommandKind::Lean => lean_stdout.clone(),
                    _ => String::new(),
                };
                ExecutionResult::from_fields(ExecutionResultFields {
                    plan: plan.clone(),
                    status: match plan.kind {
                        crate::CommandKind::Smt => ExecutionStatus::Unsat,
                        crate::CommandKind::Lean => ExecutionStatus::Failure,
                        crate::CommandKind::Kani => ExecutionStatus::Success,
                    },
                    lean_output: (plan.kind == crate::CommandKind::Lean)
                        .then(|| crate::parse_lean_output(&lean_stdout, "")),
                    stdout,
                    stderr: String::new(),
                    exit_code: Some(1),
                    backend_version: Some("tool 1.0".into()),
                    smt_output: Some(crate::SmtOutput {
                        status: Some(ExecutionStatus::Unsat),
                        statuses: vec![ExecutionStatus::Unsat],
                        error_lines: Vec::new(),
                        model: None,
                        reason_unknown: None,
                        non_response_lines: Vec::new(),
                    }),
                    artifact_digest_at_execution: plan
                        .binding
                        .as_ref()
                        .and_then(|binding| binding.input_digests().first().cloned()),
                    output_truncated: false,
                })
            }
        }

        let report = execute_report(&bundle, &artifacts, &LocationRunner { failure_line });
        let left_distributivity = report
            .obligations
            .iter()
            .find(|entry| entry.obligation_name == "left_distributivity")
            .expect("left distributivity obligation should be present");
        assert_eq!(
            left_distributivity.lean_diagnostics,
            vec!["type mismatch".to_string()]
        );
        assert_eq!(
            report
                .lean_module
                .as_ref()
                .map(|module| module.theorem_failures.clone()),
            Some(vec!["«KarpalVerify».«left_distributivity»".to_string()])
        );
    }

    #[cfg(unix)]
    #[test]
    fn non_rendering_checks_do_not_parse_current_transcript_before_receipt() {
        use std::os::unix::fs::PermissionsExt;
        let sig = AlgebraicSignature::semigroup(Sort::Int, "combine");
        let bundle = ObligationBundle::semigroup_in(
            "sum_semigroup",
            Origin::new("karpal-core", "Semigroup for Sum<i32>"),
            &sig,
        )
        .expect("roles should resolve");
        let fixture = fixture_dir("receipt-first");
        let layout = ArtifactLayout::new(&fixture);
        let lean_tool = layout.root.join("lean-tool.sh");
        std::fs::write(
            &lean_tool,
            "#!/bin/sh\ncase \"$1\" in --version|-version) echo 'tool 1.0'; exit 0;; esac\ncat \"$1\" >/dev/null || exit $?\nexit 0\n",
        )
        .expect("fixture script should write");
        let mut permissions = std::fs::metadata(&lean_tool)
            .expect("metadata")
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&lean_tool, permissions).expect("chmod");
        let mut artifacts = crate::artifact::write_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::new(lean_tool.to_str().expect("utf8")),
            &LeanConfig::new(lean_tool.to_str().expect("utf8")),
        )
        .expect("artifacts should be written");
        artifacts
            .plans
            .retain(|plan| plan.kind == CommandKind::Lean);
        let mut report = execute_report(&bundle, &artifacts, &crate::LocalProcessRunner::new());
        crate::execution::assert_report_execution(
            &report,
            &crate::execution::ReportOracle::fixture_success()
                .require_smt_rows(false)
                .require_kani_rows(false)
                .require_lean_module(true)
                .with_lean(crate::execution::LeanExpectation::clean().trusted(true)),
            "report receipt-first Lean control",
        );
        {
            let raw = report
                .lean_module
                .as_mut()
                .expect("module")
                .result
                .as_mut()
                .expect("module result");
            assert_eq!(raw.status, ExecutionStatus::Success);
            assert!(raw.is_trusted_success());
            assert!(raw.observation_matches());
            let depth = 4096;
            raw.stdout = format!(
                "{{\"severity\":\"warning\",\"message\":\"changed\",\"x\":{}0{}}}",
                "[".repeat(depth),
                "]".repeat(depth)
            );
            assert!(!raw.observation_matches());
        }
        super::LEAN_PARSE_CALLS.with(|calls| calls.set(0));
        assert_eq!(
            report.module_check(),
            SlotCheck::WrongSlot("execution changed".into())
        );
        assert_eq!(
            report.lean_check_for(&report.obligations[0]),
            SlotCheck::WrongSlot("execution changed".into())
        );
        assert_eq!(report.failure_count(), 1);
        assert!(!report.is_success());
        assert_eq!(
            report.failed_backend_details()[0].reason,
            "execution changed"
        );
        assert_eq!(super::LEAN_PARSE_CALLS.with(|calls| calls.get()), 0);
    }

    #[test]
    fn checking_evidence_status_orders_rejection_receipt_and_dry_shortcuts() {
        let plan = crate::InvocationPlan {
            kind: crate::CommandKind::Smt,
            executable: "tool".into(),
            args: Vec::new(),
            working_directory: None,
            input_files: Vec::new(),
            obligation_id: Some(0),
            binding: None,
        };
        let fields = ExecutionResultFields {
            plan,
            status: ExecutionStatus::DryRun,
            stdout: String::new(),
            stderr: String::new(),
            exit_code: None,
            backend_version: None,
            smt_output: None,
            lean_output: None,
            artifact_digest_at_execution: None,
            output_truncated: false,
        };
        let dry = ExecutionResult::from_fields(fields.clone());
        assert!(matches!(
            checking_evidence_status(&dry),
            CheckingEvidence::DryRun
        ));
        let rejected = dry.clone().with_rejection(ExecutionRejection::ForeignPlan);
        assert!(matches!(
            checking_evidence_status(&rejected),
            CheckingEvidence::WrongSlot(reason) if reason == "foreign plan"
        ));
        let mut unobserved_failure = dry;
        unobserved_failure.status = ExecutionStatus::Failure;
        assert!(matches!(
            checking_evidence_status(&unobserved_failure),
            CheckingEvidence::WrongSlot(reason) if reason == "unobserved"
        ));
        // SAFETY: these fields are the fixture's exact observed DryRun status
        // and the authority is explicitly `ObservedOnly`.
        let observed_dry = unsafe {
            ExecutionResult::from_observed_fields(
                fields,
                crate::runner::ExecutionAuthority::ObservedOnly,
            )
        };
        assert!(matches!(
            checking_evidence_status(&observed_dry),
            CheckingEvidence::WrongSlot(reason) if reason == "status"
        ));
        let mut changed = observed_dry;
        changed.status = ExecutionStatus::Failure;
        assert!(matches!(
            checking_evidence_status(&changed),
            CheckingEvidence::WrongSlot(reason) if reason == "execution changed"
        ));
    }
}
