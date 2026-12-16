// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::{
    ArtifactBatch, Certificate, DryRunner, ExecutionResult, ExecutionStatus, Obligation,
    ObligationBundle, VerifierRunner,
};

#[cfg(feature = "std")]
use std::fmt::Write as _;

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{string::String, vec::Vec};

/// Schema version for serialized verification report JSON.
pub const VERIFICATION_REPORT_SCHEMA_VERSION: &str = "1";

/// One executed backend that did not finish as a trusted success.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendFailure {
    pub backend: &'static str,
    pub obligation_id: Option<usize>,
    pub name: String,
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

    /// True when no SMT execution ran for this obligation (including a dry run).
    pub fn unrun(&self) -> bool {
        self.result
            .as_ref()
            .is_none_or(|result| result.status == ExecutionStatus::DryRun)
    }

    /// A trusted success only: the process exited 0, the status is the one the
    /// policy accepts, the transcript is unambiguous, and the result sits in
    /// the SMT slot at this row's position with a matching statement/artifact.
    /// A status field alone never promotes an obligation (nor the aggregate,
    /// nor an evidence tier).
    pub fn succeeded(&self) -> bool {
        self.result.as_ref().is_some_and(|result| {
            if result.plan.kind != crate::CommandKind::Smt {
                return false;
            }
            if let Some(id) = result.plan.obligation_id
                && id != self.obligation_id
            {
                return false;
            }
            if !result.is_trusted_success() {
                return false;
            }
            if result.plan.binding.is_some() {
                return result
                    .certificate_for(self.obligation_id, &self.obligation)
                    .is_ok();
            }
            false
        })
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"id\":{},\"name\":\"{}\",\"summary\":\"{}\",\"status\":\"{}\",\"artifact_path\":{},\"smt\":{},\"kani\":{}}}",
            self.obligation_id,
            crate::json::escape_string(&self.obligation_name),
            crate::json::escape_string(&self.summary),
            self.status()
                .map(|status| format!("{status:?}"))
                .unwrap_or_else(|| "None".into()),
            self.artifact_path
                .as_ref()
                .map(|path| format!("\"{}\"", crate::json::escape_string(path)))
                .unwrap_or_else(|| "null".into()),
            render_backend_json(self.result.as_ref()),
            render_backend_json(self.kani_result.as_ref())
        )
    }

    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "# Obligation Report");
        let _ = writeln!(out);
        let _ = writeln!(out, "- Name: `{}`", self.obligation_name);
        let _ = writeln!(out, "- Summary: `{}`", self.summary);
        let _ = writeln!(
            out,
            "- Status: `{}`",
            self.status()
                .map(|status| format!("{status:?}"))
                .unwrap_or_else(|| "None".into())
        );
        let _ = writeln!(
            out,
            "- SMT: {}",
            render_backend_markdown(self.result.as_ref())
        );
        let _ = writeln!(
            out,
            "- Kani: {}",
            render_backend_markdown(self.kani_result.as_ref())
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
    pub prelude_imports: Vec<String>,
    pub prelude_aliases: Vec<String>,
    pub diagnostics: Vec<String>,
    pub theorem_failures: Vec<String>,
    pub result: Option<ExecutionResult>,
    pub certificate: Option<Certificate>,
}

impl ModuleReport {
    pub fn status(&self) -> Option<ExecutionStatus> {
        self.result.as_ref().map(|result| result.status)
    }
}

fn backend_status_name(status: ExecutionStatus) -> String {
    format!("{status:?}").to_ascii_lowercase()
}

fn render_backend_json(result: Option<&ExecutionResult>) -> String {
    match result {
        None => "{\"status\":\"unrun\"}".into(),
        Some(result) => {
            let exit_code = result
                .exit_code
                .map(|code| code.to_string())
                .unwrap_or_else(|| "null".into());
            let artifact = result
                .plan
                .input_files
                .first()
                .map(|path| format!("\"{}\"", crate::json::escape_string(path)))
                .unwrap_or_else(|| "null".into());
            format!(
                "{{\"status\":\"{}\",\"trusted\":{},\"exit_code\":{},\"artifact\":{}}}",
                backend_status_name(result.status),
                result.is_trusted_success(),
                exit_code,
                artifact
            )
        }
    }
}

fn render_backend_markdown(result: Option<&ExecutionResult>) -> String {
    match result {
        None => "unrun".into(),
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
                "{} (trusted={}, exit={}, artifact={})",
                backend_status_name(result.status),
                result.is_trusted_success(),
                exit_code,
                artifact
            )
        }
    }
}

/// Aggregate verification report for a bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub bundle_name: String,
    pub root: String,
    pub obligations: Vec<ObligationReport>,
    pub lean_module: Option<ModuleReport>,
}

impl VerificationReport {
    pub fn obligation_count(&self) -> usize {
        self.obligations.len()
    }

    pub fn success_count(&self) -> usize {
        self.obligations
            .iter()
            .filter(|report| report.succeeded())
            .count()
    }

    pub fn executed_count(&self) -> usize {
        self.obligations
            .iter()
            .filter(|report| !report.unrun())
            .count()
    }

    pub fn unrun_count(&self) -> usize {
        self.obligation_count()
            .saturating_sub(self.executed_count())
    }

    pub fn failure_count(&self) -> usize {
        self.obligations
            .iter()
            .filter(|report| !report.unrun() && !report.succeeded())
            .count()
    }

    /// Every executed backend that did not finish as a trusted success, in
    /// report order (SMT then Kani per obligation, then the Lean module).
    pub fn failed_backend_details(&self) -> Vec<BackendFailure> {
        let mut failed = Vec::new();
        for obligation in &self.obligations {
            if let Some(result) = &obligation.result
                && result.status != ExecutionStatus::DryRun
                && !result.is_trusted_success()
            {
                failed.push(BackendFailure {
                    backend: "smt",
                    obligation_id: Some(obligation.obligation_id),
                    name: obligation.obligation_name.clone(),
                });
            }
            if let Some(result) = &obligation.kani_result
                && result.status != ExecutionStatus::DryRun
                && !result.is_trusted_success()
            {
                failed.push(BackendFailure {
                    backend: "kani",
                    obligation_id: Some(obligation.obligation_id),
                    name: obligation.obligation_name.clone(),
                });
            }
        }
        if let Some(module) = &self.lean_module
            && let Some(result) = &module.result
            && result.status != ExecutionStatus::DryRun
            && !result.is_trusted_success()
        {
            failed.push(BackendFailure {
                backend: "lean",
                obligation_id: None,
                name: module.module_name.clone(),
            });
        }
        failed
    }

    /// List every executed backend that did not finish as a trusted success.
    pub fn failed_backends(&self) -> Vec<String> {
        self.failed_backend_details()
            .into_iter()
            .map(|failure| format!("{}:{}", failure.backend, failure.name))
            .collect()
    }

    /// An aggregate success requires something to run and every executed
    /// backend to have succeeded.
    pub fn is_success(&self) -> bool {
        self.unrun_count() == 0 && self.failure_count() == 0 && self.failed_backends().is_empty()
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

        let mut out = String::new();
        let _ = write!(
            out,
            "{{\"schema_version\":\"{}\",\"bundle_name\":\"{}\",\"root\":\"{}\",\"success_count\":{},\"failure_count\":{},\"unrun_count\":{},\"obligations\":[",
            VERIFICATION_REPORT_SCHEMA_VERSION,
            crate::json::escape_string(&self.bundle_name),
            crate::json::escape_string(&self.root),
            self.success_count(),
            self.failure_count(),
            self.unrun_count()
        );

        for (idx, obligation) in self.obligations.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"id\":{},\"name\":\"{}\",\"summary\":\"{}\",\"status\":\"{}\",\"artifact_path\":{},\"lean_theorem_ref\":{},\"lean_diagnostic_count\":{},\"certificate\":{},\"kani_certificate\":{},\"lean_certificate\":{},\"smt\":{},\"kani\":{}}}",
                obligation.obligation_id,
                crate::json::escape_string(&obligation.obligation_name),
                crate::json::escape_string(&obligation.summary),
                obligation
                    .status()
                    .map(|s| format!("{s:?}"))
                    .unwrap_or_else(|| "None".into()),
                obligation
                    .artifact_path
                    .as_ref()
                    .map(|p| format!("\"{}\"", crate::json::escape_string(p)))
                    .unwrap_or_else(|| "null".into()),
                obligation
                    .lean_theorem_ref
                    .as_ref()
                    .map(|r| format!("\"{}\"", crate::json::escape_string(r)))
                    .unwrap_or_else(|| "null".into()),
                obligation.lean_diagnostics.len(),
                obligation
                    .certificate
                    .as_ref()
                    .map(render_certificate_json)
                    .unwrap_or_else(|| "null".into()),
                obligation
                    .kani_certificate
                    .as_ref()
                    .map(render_certificate_json)
                    .unwrap_or_else(|| "null".into()),
                obligation
                    .lean_certificate
                    .as_ref()
                    .map(render_certificate_json)
                    .unwrap_or_else(|| "null".into()),
                render_backend_json(obligation.result.as_ref()),
                render_backend_json(obligation.kani_result.as_ref())
            );
        }
        out.push(']');
        let lean_result = self
            .lean_module
            .as_ref()
            .and_then(|module| module.result.as_ref());
        let _ = write!(out, ",\"lean\":{}", render_backend_json(lean_result));
        if let Some(module) = &self.lean_module {
            let _ = write!(
                out,
                ",\"lean_module\":{{\"module_name\":\"{}\",\"status\":\"{}\",\"theorem_count\":{},\"import_count\":{},\"alias_count\":{},\"diagnostic_count\":{},\"theorem_failure_count\":{},\"certificate\":{}}}",
                crate::json::escape_string(&module.module_name),
                module
                    .status()
                    .map(|s| format!("{s:?}"))
                    .unwrap_or_else(|| "None".into()),
                module.theorem_refs.len(),
                module.prelude_imports.len(),
                module.prelude_aliases.len(),
                module.diagnostics.len(),
                module.theorem_failures.len(),
                module
                    .certificate
                    .as_ref()
                    .map(render_certificate_json)
                    .unwrap_or_else(|| "null".into())
            );
        }
        out.push('}');
        out
    }

    #[cfg(feature = "std")]
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "# Verification Report");
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "- Schema version: `{}`",
            VERIFICATION_REPORT_SCHEMA_VERSION
        );
        let _ = writeln!(out, "- Bundle: `{}`", self.bundle_name);
        let _ = writeln!(out, "- Root: `{}`", self.root);
        let _ = writeln!(out, "- Successes: {}", self.success_count());
        let _ = writeln!(out, "- Failures: {}", self.failure_count());
        let _ = writeln!(out, "- unrun={}", self.unrun_count());
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "| Obligation | Status | Artifact | Lean theorem | Lean diagnostics | SMT certificate | Kani certificate | Lean certificate | SMT backend | Kani backend |"
        );
        let _ = writeln!(out, "|---|---|---|---|---|---|---|---|---|---|");
        for obligation in &self.obligations {
            let _ = writeln!(
                out,
                "| `{}` | `{}` | `{}` | `{}` | `{}` | `{}` | `{}` | `{}` | {} | {} |",
                obligation.obligation_name,
                obligation
                    .status()
                    .map(|s| format!("{s:?}"))
                    .unwrap_or_else(|| "None".into()),
                obligation.artifact_path.as_deref().unwrap_or("-"),
                obligation.lean_theorem_ref.as_deref().unwrap_or("-"),
                if obligation.lean_diagnostics.is_empty() {
                    "-".into()
                } else {
                    obligation.lean_diagnostics.join("; ")
                },
                obligation
                    .certificate
                    .as_ref()
                    .map(|c| c.backend)
                    .unwrap_or("-"),
                obligation
                    .kani_certificate
                    .as_ref()
                    .map(|c| c.backend)
                    .unwrap_or("-"),
                obligation
                    .lean_certificate
                    .as_ref()
                    .map(|c| c.backend)
                    .unwrap_or("-"),
                render_backend_markdown(obligation.result.as_ref()),
                render_backend_markdown(obligation.kani_result.as_ref())
            );
        }
        let lean_result = self
            .lean_module
            .as_ref()
            .and_then(|module| module.result.as_ref());
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "Lean backend: {}",
            render_backend_markdown(lean_result)
        );
        if let Some(module) = &self.lean_module {
            let _ = writeln!(out);
            let _ = writeln!(out, "Lean module: `{}`", module.module_name);
            let _ = writeln!(out, "Lean theorems: {}", module.theorem_refs.len());
            let _ = writeln!(out, "Lean imports: {}", module.prelude_imports.len());
            let _ = writeln!(out, "Lean aliases: {}", module.prelude_aliases.len());
            let _ = writeln!(out, "Lean diagnostics: {}", module.diagnostics.len());
            let _ = writeln!(
                out,
                "Lean theorem failures: {}",
                module.theorem_failures.len()
            );
            let _ = writeln!(
                out,
                "Lean certificate: `{}`",
                module
                    .certificate
                    .as_ref()
                    .map(|c| c.witness_ref.as_str())
                    .unwrap_or("-")
            );
        }
        out
    }
}

/// Build a dry-run report without spawning external tools.
pub fn dry_run_report(bundle: &ObligationBundle, artifacts: &ArtifactBatch) -> VerificationReport {
    execute_report(bundle, artifacts, &DryRunner)
}

fn run_checked(runner: &impl VerifierRunner, plan: &crate::InvocationPlan) -> ExecutionResult {
    let result = runner.run(plan);
    if result.belongs_to(plan) {
        result
    } else {
        ExecutionResult::foreign_plan_result(plan)
    }
}

fn wrong_subject_result(plan: &crate::InvocationPlan, reason: &str) -> ExecutionResult {
    ExecutionResult {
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
    }
}

fn wrong_slot_plan(
    artifacts: &ArtifactBatch,
    kind: crate::CommandKind,
    id: usize,
) -> Option<(&crate::InvocationPlan, &'static str)> {
    if kind == crate::CommandKind::Smt
        && let Some(plan) = artifacts
            .plans
            .iter()
            .find(|plan| plan.obligation_id == Some(id) && plan.kind != kind)
    {
        return Some((plan, "kind"));
    }
    if let Some(plan) = artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == kind && plan.obligation_id != Some(id))
    {
        return Some((plan, "position"));
    }
    None
}

fn evaluate_slot(
    result: ExecutionResult,
    expected_kind: crate::CommandKind,
    expected_position: Option<usize>,
    position: usize,
    obligation: &Obligation,
) -> ExecutionResult {
    if result.plan.kind != expected_kind {
        return wrong_subject_result(&result.plan, "kind");
    }
    if let Some(position) = expected_position
        && result.plan.obligation_id != Some(position)
    {
        return wrong_subject_result(&result.plan, "position");
    }
    if matches!(
        result.status,
        ExecutionStatus::DryRun | ExecutionStatus::Failure
    ) {
        return result;
    }
    match result.certificate_for(position, obligation) {
        Err(crate::TrustError::Invalid(_)) | Err(crate::TrustError::Mismatch { .. }) => {
            wrong_subject_result(&result.plan, "statement")
        }
        Err(crate::TrustError::ArtifactMismatch { .. }) => {
            wrong_subject_result(&result.plan, "artifact")
        }
        Err(crate::TrustError::Unbound) => wrong_subject_result(&result.plan, "unbound"),
        Ok(_) => result,
    }
}

/// Execute all plans in an artifact batch and attach results back to obligations.
pub fn execute_report(
    bundle: &ObligationBundle,
    artifacts: &ArtifactBatch,
    runner: &impl VerifierRunner,
) -> VerificationReport {
    let lean_record = artifacts
        .records
        .iter()
        .find(|record| record.path.ends_with(".lean"));
    let mut lean_result = lean_record.and_then(|record| {
        artifacts
            .plans
            .iter()
            .find(|plan| {
                plan.kind == crate::CommandKind::Lean
                    && plan.input_files.iter().any(|f| f == &record.path)
            })
            .map(|plan| run_checked(runner, plan))
    });

    let mut obligations = Vec::new();

    for (id, obligation) in bundle.obligations().iter().enumerate() {
        let artifact_path = artifacts
            .record(crate::ArtifactKind::Smt, id)
            .map(|record| record.path.clone());
        let (result, certificate) = match artifacts.plan(crate::CommandKind::Smt, id) {
            Some(plan) => {
                let raw = run_checked(runner, plan);
                let checked = evaluate_slot(raw, crate::CommandKind::Smt, Some(id), id, obligation);
                let certificate = if checked.status == ExecutionStatus::DryRun {
                    None
                } else {
                    certificate_for_obligation(&checked, id, obligation, artifact_path.clone())
                        .unwrap_or(None)
                };
                (Some(checked), certificate)
            }
            None => match wrong_slot_plan(artifacts, crate::CommandKind::Smt, id) {
                Some((plan, reason)) => (Some(wrong_subject_result(plan, reason)), None),
                None => (None, None),
            },
        };
        let kani_artifact_path = artifacts
            .record(crate::ArtifactKind::Kani, id)
            .map(|record| record.path.clone());
        let (kani_result, kani_certificate) = match artifacts.plan(crate::CommandKind::Kani, id) {
            Some(plan) => {
                let raw = run_checked(runner, plan);
                let checked =
                    evaluate_slot(raw, crate::CommandKind::Kani, Some(id), id, obligation);
                let certificate = if checked.status == ExecutionStatus::DryRun {
                    None
                } else {
                    certificate_for_obligation(&checked, id, obligation, kani_artifact_path.clone())
                        .unwrap_or(None)
                };
                (Some(checked), certificate)
            }
            None => match wrong_slot_plan(artifacts, crate::CommandKind::Kani, id) {
                Some((plan, reason)) => (Some(wrong_subject_result(plan, reason)), None),
                None => (None, None),
            },
        };
        let lean_export = artifacts.lean_export.as_ref();
        let lean_theorem = lean_export.and_then(|export| export.theorems.get(id));
        let lean_theorem_ref = lean_export.and_then(|export| {
            lean_theorem.map(|theorem| theorem.witness_ref(&export.module_name))
        });
        let lean_diagnostics = lean_result
            .as_ref()
            .and_then(|result| result.lean_output.as_ref())
            .and_then(|output| {
                lean_theorem.map(|theorem| {
                    output
                        .theorem_diagnostics(theorem)
                        .into_iter()
                        .map(|diagnostic| diagnostic.message.clone())
                        .collect::<Vec<_>>()
                })
            })
            .unwrap_or_default();
        let mut lean_certificate = None;
        if let Some(result) = lean_result.take() {
            let checked = evaluate_slot(result, crate::CommandKind::Lean, None, id, obligation);
            if checked.status != ExecutionStatus::DryRun {
                lean_certificate = certificate_for_witness(
                    &checked,
                    id,
                    obligation,
                    lean_record.map(|record| record.path.clone()),
                );
            }
            lean_result = Some(checked);
        }

        obligations.push(ObligationReport {
            obligation_id: id,
            obligation: obligation.clone(),
            obligation_name: obligation.name.clone(),
            summary: obligation.summary(),
            artifact_path,
            lean_theorem_ref,
            lean_diagnostics,
            result,
            certificate,
            kani_result,
            kani_certificate,
            lean_certificate,
        });
    }

    let lean_module = lean_record.map(|record| {
        let theorem_refs = artifacts
            .lean_export
            .as_ref()
            .map(|export| {
                export
                    .theorems
                    .iter()
                    .map(|theorem| theorem.witness_ref(&export.module_name))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let prelude_imports = artifacts
            .lean_export
            .as_ref()
            .map(|export| {
                export
                    .prelude
                    .imports
                    .iter()
                    .map(|import| import.module.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let prelude_aliases = artifacts
            .lean_export
            .as_ref()
            .map(|export| {
                export
                    .prelude
                    .aliases
                    .iter()
                    .map(|alias| format!("{} := {}", alias.alias, alias.target))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let diagnostics = lean_result
            .as_ref()
            .and_then(|result| result.lean_output.as_ref())
            .map(|output| {
                output
                    .diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic.message.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let theorem_failures = match (
            artifacts.lean_export.as_ref(),
            lean_result
                .as_ref()
                .and_then(|result| result.lean_output.as_ref()),
        ) {
            (Some(export), Some(output)) => export
                .theorems
                .iter()
                .filter(|theorem| output.has_theorem_failure(theorem))
                .map(|theorem| theorem.witness_ref(&export.module_name))
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        let certificate = lean_result.as_ref().and_then(|result| {
            certificate_for_module(
                result,
                &record.name,
                Some(record.path.clone()),
                theorem_refs.len(),
            )
        });

        ModuleReport {
            module_name: record.name.clone(),
            artifact_path: Some(record.path.clone()),
            theorem_refs,
            prelude_imports,
            prelude_aliases,
            diagnostics,
            theorem_failures,
            result: lean_result.clone(),
            certificate,
        }
    });

    VerificationReport {
        bundle_name: bundle.name.clone(),
        root: artifacts.root.clone(),
        obligations,
        lean_module,
    }
}

fn certificate_for_obligation(
    result: &ExecutionResult,
    position: usize,
    obligation: &Obligation,
    artifact_path: Option<String>,
) -> Result<Option<Certificate>, crate::TrustError> {
    let Some(mut cert) = result.certificate_for(position, obligation)? else {
        return Ok(None);
    };
    if cert.artifact_path.is_none()
        && let Some(path) = artifact_path
    {
        cert = cert.with_artifact_path(path);
    }
    Ok(Some(cert))
}

fn certificate_for_witness(
    result: &ExecutionResult,
    position: usize,
    obligation: &Obligation,
    artifact_path: Option<String>,
) -> Option<Certificate> {
    let mut cert = match certificate_for_obligation(result, position, obligation, artifact_path) {
        Ok(Some(cert)) => cert,
        Ok(None) | Err(_) => return None,
    };
    if let Some(version) = &result.backend_version {
        cert = cert.with_backend_version(version.clone());
    }
    if let Some(path) = result.plan.input_files.first().cloned()
        && cert.artifact_path.is_none()
    {
        cert = cert.with_artifact_path(path);
    }
    Some(cert)
}

fn certificate_for_module(
    result: &ExecutionResult,
    module_name: &str,
    artifact_path: Option<String>,
    theorem_count: usize,
) -> Option<Certificate> {
    if !result.is_trusted_success() {
        return None;
    }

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

    if let Some(path) = artifact_path {
        cert = cert.with_artifact_path(path);
    }

    Some(cert)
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

    #[test]
    fn successful_execution_yields_certificates() {
        let sig = AlgebraicSignature::semigroup(Sort::Int, "combine");
        let bundle = ObligationBundle::semigroup_in(
            "sum_semigroup",
            Origin::new("karpal-core", "Semigroup for Sum<i32>"),
            &sig,
        )
        .expect("roles should resolve");
        let layout = ArtifactLayout::new("target/karpal-verify-report-test-2");
        let artifacts = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        )
        .expect("dry run artifacts should be created");

        struct SuccessRunner;
        impl VerifierRunner for SuccessRunner {
            fn run(&self, plan: &crate::InvocationPlan) -> ExecutionResult {
                ExecutionResult {
                    plan: plan.clone(),
                    status: match plan.kind {
                        crate::CommandKind::Smt => ExecutionStatus::Unsat,
                        crate::CommandKind::Lean | crate::CommandKind::Kani => {
                            ExecutionStatus::Success
                        }
                    },
                    stdout: match plan.kind {
                        crate::CommandKind::Smt => "unsat".into(),
                        crate::CommandKind::Kani => "VERIFICATION:- SUCCESSFUL".into(),
                        crate::CommandKind::Lean => String::new(),
                    },
                    stderr: String::new(),
                    exit_code: Some(0),
                    backend_version: Some("tool 1.0".into()),
                    smt_output: Some(crate::SmtOutput {
                        status: Some(ExecutionStatus::Unsat),
                        statuses: vec![ExecutionStatus::Unsat],
                        error_lines: Vec::new(),
                        model: None,
                        reason_unknown: None,
                        non_response_lines: Vec::new(),
                    }),
                    lean_output: (plan.kind == crate::CommandKind::Lean).then(|| {
                        crate::LeanOutput {
                            diagnostics: vec![crate::LeanDiagnostic {
                                file: Some("lean/KarpalVerify.lean".into()),
                                line: Some(7),
                                column: Some(2),
                                severity: "warning".into(),
                                message: "unsolved goals in theorem associativity".into(),
                                theorem_hits: vec!["associativity".into()],
                            }],
                            theorem_hits: vec!["associativity".into()],
                            sorry_count: 0,
                            malformed_lines: Vec::new(),
                        }
                    }),
                    artifact_digest_at_execution: plan
                        .binding
                        .as_ref()
                        .and_then(|binding| binding.input_digests().first().cloned()),
                    output_truncated: false,
                }
            }
        }

        let report = execute_report(&bundle, &artifacts, &SuccessRunner);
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
            Some("KarpalVerify.associativity")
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
            Some(vec!["KarpalVerify.associativity".to_string()])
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
        };

        let json = report.to_json();
        let markdown = report.to_markdown();
        assert!(json.contains("\"schema_version\":\"1\""));
        assert!(json.contains("\"bundle_name\":\"demo\""));
        assert!(markdown.contains("# Verification Report"));
        assert!(markdown.contains("Schema version: `1`"));
        assert!(markdown.contains("`assoc`"));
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
                ExecutionResult {
                    plan: plan.clone(),
                    status: match plan.kind {
                        crate::CommandKind::Smt => ExecutionStatus::Unsat,
                        crate::CommandKind::Lean => ExecutionStatus::Failure,
                        crate::CommandKind::Kani => ExecutionStatus::Success,
                    },
                    stdout: String::new(),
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
                    lean_output: (plan.kind == crate::CommandKind::Lean).then(|| {
                        crate::LeanOutput {
                            diagnostics: vec![crate::LeanDiagnostic {
                                file: Some("lean/KarpalVerify.lean".into()),
                                line: Some(9),
                                column: Some(2),
                                severity: "error".into(),
                                message: "unsolved goals in theorem left_distributivity".into(),
                                theorem_hits: vec!["left_distributivity".into()],
                            }],
                            theorem_hits: vec!["left_distributivity".into()],
                            sorry_count: 0,
                            malformed_lines: Vec::new(),
                        }
                    }),
                    artifact_digest_at_execution: plan
                        .binding
                        .as_ref()
                        .and_then(|binding| binding.input_digests().first().cloned()),
                    output_truncated: false,
                }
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
            Some(vec!["KarpalVerify.left_distributivity".to_string()])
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
                ExecutionResult {
                    plan: plan.clone(),
                    status: match plan.kind {
                        crate::CommandKind::Smt => ExecutionStatus::Unsat,
                        crate::CommandKind::Lean => ExecutionStatus::Failure,
                        crate::CommandKind::Kani => ExecutionStatus::Success,
                    },
                    stdout: String::new(),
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
                    lean_output: (plan.kind == crate::CommandKind::Lean).then(|| {
                        crate::LeanOutput {
                            diagnostics: vec![crate::LeanDiagnostic {
                                file: Some("lean/KarpalVerify.lean".into()),
                                line: Some(self.failure_line),
                                column: Some(2),
                                severity: "error".into(),
                                message: "type mismatch".into(),
                                theorem_hits: Vec::new(),
                            }],
                            theorem_hits: Vec::new(),
                            sorry_count: 0,
                            malformed_lines: Vec::new(),
                        }
                    }),
                    artifact_digest_at_execution: plan
                        .binding
                        .as_ref()
                        .and_then(|binding| binding.input_digests().first().cloned()),
                    output_truncated: false,
                }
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
            Some(vec!["KarpalVerify.left_distributivity".to_string()])
        );
    }
}
