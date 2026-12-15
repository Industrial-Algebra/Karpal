// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::{
    Certificate, CommandKind, InvocationPlan, LeanCertificate, LeanTheorem, SmtCertificate,
    VerificationBackend,
};

#[cfg(feature = "std")]
use std::process::Command;

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{string::String, vec::Vec};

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
        if let Some(first) = self.error_lines.first() {
            return SmtVerdict::Untrusted(format!("solver reported an error: {first}"));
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanOutput {
    pub diagnostics: Vec<LeanDiagnostic>,
    pub theorem_hits: Vec<String>,
    pub sorry_count: usize,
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
}

impl ExecutionResult {
    pub fn verification_policy(&self) -> VerificationPolicy {
        VerificationPolicy::for_kind(self.plan.kind)
    }

    pub fn is_success(&self) -> bool {
        self.verification_policy().accepts(self.status)
    }

    pub fn is_trusted_success(&self) -> bool {
        let policy = self.verification_policy();
        if self.exit_code != Some(0) || !policy.accepts(self.status) {
            return false;
        }
        match self.plan.kind {
            CommandKind::Smt => {
                let Some(output) = &self.smt_output else {
                    return false;
                };
                if !output.error_lines.is_empty() || output.statuses.len() != 1 {
                    return false;
                }
                let verdict_status = match output.verdict() {
                    SmtVerdict::Sat => ExecutionStatus::Sat,
                    SmtVerdict::Unsat => ExecutionStatus::Unsat,
                    SmtVerdict::Unknown => ExecutionStatus::Unknown,
                    SmtVerdict::Untrusted(_) => return false,
                };
                verdict_status == policy.success_status
            }
            CommandKind::Lean => self
                .lean_output
                .as_ref()
                .is_some_and(|output| output.sorry_count == 0),
            CommandKind::Kani => true,
        }
    }

    pub fn certificate_for_obligation(&self, obligation: &str) -> Option<Certificate> {
        if !self.is_trusted_success() {
            return None;
        }

        let backend = match self.plan.kind {
            CommandKind::Smt => SmtCertificate::NAME,
            CommandKind::Lean => LeanCertificate::NAME,
            CommandKind::Kani => crate::KaniCertificate::NAME,
        };

        let witness = format!(
            "{}:{}",
            self.plan.executable,
            self.verification_policy().witness_suffix
        );

        let artifact_path = self.plan.input_files.first().cloned();
        let mut cert = Certificate::new(backend, obligation, witness);
        if let Some(version) = &self.backend_version {
            cert = cert.with_backend_version(version.clone());
        }
        if let Some(path) = artifact_path {
            cert = cert.with_artifact_path(path);
        }
        Some(cert)
    }
}

/// Runner abstraction for dry-run and local-process verification.
pub trait VerifierRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult;

    fn run_all(&self, plans: &[InvocationPlan]) -> Vec<ExecutionResult> {
        plans.iter().map(|plan| self.run(plan)).collect()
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
        }
    }
}

/// Local process runner using `std::process::Command`.
#[cfg(feature = "std")]
pub struct LocalProcessRunner;

#[cfg(feature = "std")]
impl VerifierRunner for LocalProcessRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        let mut command = Command::new(&plan.executable);
        command.args(&plan.args);
        if let Some(dir) = &plan.working_directory {
            command.current_dir(dir);
        }

        let backend_version = probe_backend_version(&plan.executable);

        match command.output() {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
                let smt_output = match plan.kind {
                    CommandKind::Smt => Some(parse_smt_output(&stdout)),
                    CommandKind::Lean | CommandKind::Kani => None,
                };
                let lean_output = match plan.kind {
                    CommandKind::Lean => Some(parse_lean_output(&stdout, &stderr)),
                    CommandKind::Smt | CommandKind::Kani => None,
                };
                let status = classify_status(plan.kind, output.status.success(), &stdout, &stderr);
                ExecutionResult {
                    plan: plan.clone(),
                    status,
                    stdout,
                    stderr,
                    exit_code: output.status.code(),
                    backend_version,
                    smt_output,
                    lean_output,
                }
            }
            Err(err) => ExecutionResult {
                plan: plan.clone(),
                status: ExecutionStatus::Failure,
                stdout: String::new(),
                stderr: err.to_string(),
                exit_code: None,
                backend_version,
                smt_output: None,
                lean_output: None,
            },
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
            match parse_smt_output(stdout).verdict() {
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
        // Kani's own text is not interpreted because no Kani was available to learn its
        // transcript format from; a Kani run is only ever as trusted as its exit status.
        CommandKind::Kani => {
            if process_success {
                ExecutionStatus::Success
            } else {
                ExecutionStatus::Failure
            }
        }
    }
}

/// Parse SMT solver output into structured details.
pub fn parse_smt_output(stdout: &str) -> SmtOutput {
    let mut status = None;
    let mut statuses = Vec::new();
    let mut error_lines = Vec::new();
    let mut model_lines = Vec::new();
    let mut reason_unknown = None;
    let mut capture_model = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        match trimmed {
            "sat" => {
                if status.is_none() {
                    status = Some(ExecutionStatus::Sat);
                }
                statuses.push(ExecutionStatus::Sat);
                capture_model = true;
                continue;
            }
            "unsat" => {
                if status.is_none() {
                    status = Some(ExecutionStatus::Unsat);
                }
                statuses.push(ExecutionStatus::Unsat);
                continue;
            }
            "unknown" => {
                if status.is_none() {
                    status = Some(ExecutionStatus::Unknown);
                }
                statuses.push(ExecutionStatus::Unknown);
                continue;
            }
            _ => {}
        }

        if trimmed.starts_with("(error") || trimmed.starts_with("error:") {
            error_lines.push(trimmed.to_string());
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("(:reason-unknown") {
            reason_unknown = Some(
                rest.trim()
                    .trim_end_matches(')')
                    .trim()
                    .trim_matches('"')
                    .to_string(),
            );
            continue;
        }

        if capture_model && !trimmed.is_empty() {
            model_lines.push(trimmed.to_string());
        }
    }

    SmtOutput {
        status,
        statuses,
        error_lines,
        model: (!model_lines.is_empty()).then(|| model_lines.join("\n")),
        reason_unknown,
    }
}

/// Parse the first SMT solver status token from stdout.
pub fn parse_smt_status(stdout: &str) -> Option<ExecutionStatus> {
    parse_smt_output(stdout).status
}

impl LeanOutput {
    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == "error")
            .count()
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
pub fn parse_lean_output(stdout: &str, stderr: &str) -> LeanOutput {
    let mut diagnostics = Vec::new();
    let mut theorem_hits = Vec::new();

    for line in stdout.lines().chain(stderr.lines()) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(diagnostic) = parse_lean_diagnostic_line(trimmed) {
            theorem_hits.extend(diagnostic.theorem_hits.iter().cloned());
            diagnostics.push(diagnostic);
            continue;
        }

        theorem_hits.extend(extract_theorem_hits(trimmed));
    }

    theorem_hits.sort();
    theorem_hits.dedup();
    let sorry_count = diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.severity == "warning" && diagnostic.message.contains("sorry")
        })
        .count();

    LeanOutput {
        diagnostics,
        theorem_hits,
        sorry_count,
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
fn probe_backend_version(executable: &str) -> Option<String> {
    let probes = [["--version"], ["-version"]];
    for args in probes {
        if let Ok(output) = Command::new(executable).args(args).output()
            && output.status.success()
        {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !text.is_empty() {
                return Some(text.lines().next().unwrap_or_default().to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plan(kind: CommandKind) -> InvocationPlan {
        InvocationPlan {
            kind,
            executable: "tool".into(),
            args: vec!["input".into()],
            working_directory: None,
            input_files: vec!["input".into()],
            obligation_id: None,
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

        let parsed = parse_smt_output("sat\n(model\n  (define-fun x () Int 1)\n)");
        assert_eq!(parsed.status, Some(ExecutionStatus::Sat));
        assert!(parsed.model.as_deref().unwrap().contains("define-fun x"));

        let parsed = parse_smt_output("unknown\n(:reason-unknown \"incomplete\")");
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
        let result = ExecutionResult {
            plan: sample_plan(CommandKind::Smt),
            status: ExecutionStatus::Unsat,
            stdout: "unsat".into(),
            stderr: String::new(),
            exit_code: Some(0),
            backend_version: Some("Z3 4.13.0".into()),
            smt_output: Some(parse_smt_output("unsat")),
            lean_output: None,
        };
        let cert = result
            .certificate_for_obligation("karpal-core::Semigroup for i32 [associativity]")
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
