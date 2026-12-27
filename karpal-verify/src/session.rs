// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::{
    ArtifactLayout, DryRunner, LeanConfig, LeanManifestReportFiles, LocalProcessRunner,
    ObligationBundle, SmtConfig, VerificationReport, VerifierRunner, dry_run_bundle_artifacts,
    dry_run_report, execute_report, write_bundle_artifacts,
};
#[cfg(feature = "amari")]
use crate::{StatisticalVerification, ThreeTierVerificationReport, three_tier_report};
use std::{fs, io, path::Path, string::String};

/// Schema version for CI-oriented verification sidecar/report-file metadata.
pub const VERIFICATION_SIDECAR_SCHEMA_VERSION: &str = "1";

/// Default file stem used for CI-oriented verification summaries.
pub const DEFAULT_REPORT_STEM: &str = "verification-report";

/// Paths written for CI-oriented report summaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportFiles {
    pub json_path: String,
    pub markdown_path: String,
    /// Construction-time diagnostics sidecar written when the report was
    /// produced; this is a snapshot, not a claimed live view of later edits.
    pub lean_diagnostics_json_path: Option<String>,
    pub lean_manifest_path: Option<String>,
    pub three_tier_json_path: Option<String>,
    pub three_tier_markdown_path: Option<String>,
}

/// End-to-end verification session configuration for a bundle.
#[derive(Debug, Clone)]
pub struct VerificationSession {
    bundle: ObligationBundle,
    layout: ArtifactLayout,
    lean_module_name: String,
    smt: SmtConfig,
    lean: LeanConfig,
    report_stem: String,
    #[cfg(feature = "amari")]
    statistical_verifications: Vec<StatisticalVerification>,
}

impl VerificationSession {
    pub fn new(
        bundle: ObligationBundle,
        layout: ArtifactLayout,
        lean_module_name: impl Into<String>,
    ) -> Self {
        Self {
            bundle,
            layout,
            lean_module_name: lean_module_name.into(),
            smt: SmtConfig::default(),
            lean: LeanConfig::default(),
            report_stem: DEFAULT_REPORT_STEM.into(),
            #[cfg(feature = "amari")]
            statistical_verifications: Vec::new(),
        }
    }

    pub fn with_smt_config(mut self, smt: SmtConfig) -> Self {
        self.smt = smt;
        self
    }

    pub fn with_lean_config(mut self, lean: LeanConfig) -> Self {
        self.lean = lean;
        self
    }

    pub fn with_report_stem(mut self, report_stem: impl Into<String>) -> Self {
        self.report_stem = report_stem.into();
        self
    }

    #[cfg(feature = "amari")]
    pub fn with_statistical_verification(mut self, verification: StatisticalVerification) -> Self {
        self.statistical_verifications.push(verification);
        self
    }

    #[cfg(feature = "amari")]
    pub fn with_statistical_verifications(
        mut self,
        verifications: impl IntoIterator<Item = StatisticalVerification>,
    ) -> Self {
        self.statistical_verifications.extend(verifications);
        self
    }

    pub fn bundle(&self) -> &ObligationBundle {
        &self.bundle
    }

    pub fn layout(&self) -> &ArtifactLayout {
        &self.layout
    }

    pub fn lean_module_name(&self) -> &str {
        &self.lean_module_name
    }

    pub fn report_stem(&self) -> &str {
        &self.report_stem
    }

    /// Build dry-run artifacts and return the attached verification report.
    pub fn dry_run_report(&self) -> io::Result<VerificationReport> {
        let artifacts = dry_run_bundle_artifacts(
            &self.bundle,
            &self.layout,
            &self.lean_module_name,
            &self.smt,
            &self.lean,
        )
        .map_err(|error| io::Error::other(error.to_string()))?;
        Ok(dry_run_report(&self.bundle, &artifacts))
    }

    /// Build artifacts, execute plans, and return the resulting verification report.
    pub fn verify_report(&self, runner: &impl VerifierRunner) -> io::Result<VerificationReport> {
        let artifacts = write_bundle_artifacts(
            &self.bundle,
            &self.layout,
            &self.lean_module_name,
            &self.smt,
            &self.lean,
        )
        .map_err(|error| io::Error::other(error.to_string()))?;
        Ok(execute_report(&self.bundle, &artifacts, runner))
    }

    /// Build artifacts, execute plans locally, and return the resulting verification report.
    pub fn verify_local_report(&self) -> io::Result<VerificationReport> {
        self.verify_report(&LocalProcessRunner::new())
    }

    /// Build artifacts, execute plans, and write JSON / Markdown summaries beside them.
    pub fn verify_with_ci_outputs(
        &self,
        runner: &impl VerifierRunner,
    ) -> io::Result<VerificationOutput> {
        let artifacts = write_bundle_artifacts(
            &self.bundle,
            &self.layout,
            &self.lean_module_name,
            &self.smt,
            &self.lean,
        )
        .map_err(|error| io::Error::other(error.to_string()))?;
        let report = execute_report(&self.bundle, &artifacts, runner);
        let report_files = write_report_files(
            &self.layout.root,
            &self.report_stem,
            &self.bundle,
            &report,
            artifacts.lean_manifest.as_ref(),
            #[cfg(feature = "amari")]
            &self.statistical_verifications,
        )?;
        Ok(VerificationOutput {
            report,
            report_files,
        })
    }

    /// Build artifacts, execute plans locally, and write CI-oriented summaries.
    pub fn verify_local_with_ci_outputs(&self) -> io::Result<VerificationOutput> {
        self.verify_with_ci_outputs(&LocalProcessRunner::new())
    }

    /// Build artifacts via the real writer, then execute a dry-run runner.
    pub fn verify_with_dry_runner(&self) -> io::Result<VerificationReport> {
        self.verify_report(&DryRunner)
    }
}

/// Report plus the CI-oriented files written beside generated artifacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationOutput {
    pub report: VerificationReport,
    pub report_files: ReportFiles,
}

/// One-shot orchestration helper.
pub fn verify_bundle(
    bundle: &ObligationBundle,
    layout: &ArtifactLayout,
    lean_module_name: &str,
    smt: &SmtConfig,
    lean: &LeanConfig,
    runner: &impl VerifierRunner,
) -> io::Result<VerificationReport> {
    VerificationSession::new(bundle.clone(), layout.clone(), lean_module_name)
        .with_smt_config(smt.clone())
        .with_lean_config(lean.clone())
        .verify_report(runner)
}

/// One-shot orchestration helper that also writes CI-oriented report files.
pub fn verify_bundle_with_ci_outputs(
    bundle: &ObligationBundle,
    layout: &ArtifactLayout,
    lean_module_name: &str,
    smt: &SmtConfig,
    lean: &LeanConfig,
    runner: &impl VerifierRunner,
) -> io::Result<VerificationOutput> {
    VerificationSession::new(bundle.clone(), layout.clone(), lean_module_name)
        .with_smt_config(smt.clone())
        .with_lean_config(lean.clone())
        .verify_with_ci_outputs(runner)
}

fn write_report_files(
    root: impl AsRef<Path>,
    report_stem: &str,
    bundle: &ObligationBundle,
    report: &VerificationReport,
    lean_manifest: Option<&crate::artifact::LeanManifest>,
    #[cfg(feature = "amari")] statistical_verifications: &[StatisticalVerification],
) -> io::Result<ReportFiles> {
    #[cfg(not(feature = "amari"))]
    let _ = bundle;
    let root = root.as_ref();
    fs::create_dir_all(root)?;

    let lean_manifest_path = report
        .lean_module
        .as_ref()
        .map(|module| {
            let directory = module
                .artifact_path
                .as_deref()
                .and_then(|path| Path::new(path).parent())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| root.join("lean"));
            path_to_string(&directory.join(format!("{}.manifest.json", module.module_name)))
        })
        .transpose()?;

    let lean_diagnostics_json_path = report
        .lean_module
        .as_ref()
        .map(|_| -> io::Result<String> {
            let path = root.join(format!("{report_stem}.lean-diagnostics.json"));
            fs::write(&path, render_lean_diagnostics_json(report))?;
            path_to_string(&path)
        })
        .transpose()?;

    #[cfg(feature = "amari")]
    let three_tier = (!statistical_verifications.is_empty())
        .then(|| three_tier_report(bundle, statistical_verifications, Some(report)));
    #[cfg(feature = "amari")]
    let three_tier_json_path = if let Some(three_tier) = &three_tier {
        let path = root.join(format!("{report_stem}.three-tier.json"));
        fs::write(
            &path,
            render_three_tier_json_with_links(three_tier, report_stem, root)?,
        )?;
        Some(path_to_string(&path)?)
    } else {
        None
    };
    #[cfg(feature = "amari")]
    let three_tier_markdown_path = if let Some(three_tier) = &three_tier {
        let path = root.join(format!("{report_stem}.three-tier.md"));
        fs::write(
            &path,
            render_three_tier_markdown_with_links(three_tier, report_stem, root)?,
        )?;
        Some(path_to_string(&path)?)
    } else {
        None
    };
    #[cfg(not(feature = "amari"))]
    let three_tier_json_path = None;
    #[cfg(not(feature = "amari"))]
    let three_tier_markdown_path = None;

    let json_path = root.join(format!("{report_stem}.json"));
    let markdown_path = root.join(format!("{report_stem}.md"));
    let report_files = ReportFiles {
        json_path: path_to_string(&json_path)?,
        markdown_path: path_to_string(&markdown_path)?,
        lean_diagnostics_json_path,
        lean_manifest_path,
        three_tier_json_path,
        three_tier_markdown_path,
    };
    fs::write(
        &json_path,
        render_report_json_with_links(report, &report_files),
    )?;
    fs::write(
        &markdown_path,
        render_report_markdown_with_links(report, &report_files),
    )?;
    if let (Some(path), Some(manifest)) = (&report_files.lean_manifest_path, lean_manifest) {
        write_lean_manifest_with_report_links(path, manifest, &report_files)?;
    }

    Ok(report_files)
}

fn render_report_json_with_links(report: &VerificationReport, files: &ReportFiles) -> String {
    let mut json = report.to_json();
    if json.ends_with('}') {
        json.pop();
        json.push_str(",\"report_files\":{");
        json.push_str(&format!(
            "\"schema_version\":\"{}\",\"json_path\":\"{}\",\"markdown_path\":\"{}\"",
            VERIFICATION_SIDECAR_SCHEMA_VERSION,
            crate::json::escape_string(&files.json_path),
            crate::json::escape_string(&files.markdown_path)
        ));
        if let Some(path) = &files.lean_diagnostics_json_path {
            json.push_str(&format!(
                ",\"lean_diagnostics_json_path\":\"{}\"",
                crate::json::escape_string(path)
            ));
        }
        if let Some(path) = &files.lean_manifest_path {
            json.push_str(&format!(
                ",\"lean_manifest_path\":\"{}\"",
                crate::json::escape_string(path)
            ));
        }
        if let Some(path) = &files.three_tier_json_path {
            json.push_str(&format!(
                ",\"three_tier_json_path\":\"{}\"",
                crate::json::escape_string(path)
            ));
        }
        if let Some(path) = &files.three_tier_markdown_path {
            json.push_str(&format!(
                ",\"three_tier_markdown_path\":\"{}\"",
                crate::json::escape_string(path)
            ));
        }
        json.push_str("}}");
    }
    json
}

fn render_report_markdown_with_links(report: &VerificationReport, files: &ReportFiles) -> String {
    let mut markdown = report.to_markdown();
    markdown.push_str("\nReport files:\n");
    markdown.push_str(&format!(
        "- Schema version: `{}`\n",
        VERIFICATION_SIDECAR_SCHEMA_VERSION
    ));
    markdown.push_str(&format!("- JSON: `{}`\n", files.json_path));
    markdown.push_str(&format!("- Markdown: `{}`\n", files.markdown_path));
    if let Some(path) = &files.lean_diagnostics_json_path {
        markdown.push_str(&format!("- Lean diagnostics JSON: `{}`\n", path));
    }
    if let Some(path) = &files.lean_manifest_path {
        markdown.push_str(&format!("- Lean manifest: `{}`\n", path));
    }
    if let Some(path) = &files.three_tier_json_path {
        markdown.push_str(&format!("- Three-tier JSON: `{}`\n", path));
    }
    if let Some(path) = &files.three_tier_markdown_path {
        markdown.push_str(&format!("- Three-tier Markdown: `{}`\n", path));
    }
    markdown
}

#[cfg(feature = "amari")]
fn render_three_tier_json_with_links(
    report: &ThreeTierVerificationReport,
    report_stem: &str,
    root: &Path,
) -> io::Result<String> {
    let mut json = report.to_json();
    if json.ends_with('}') {
        json.pop();
        json.push_str(",\"report_files\":{");
        json.push_str(&format!(
            "\"schema_version\":\"{}\",\"json_path\":\"{}\",\"markdown_path\":\"{}\"",
            VERIFICATION_SIDECAR_SCHEMA_VERSION,
            crate::json::escape_string(&path_to_string(
                &root.join(format!("{report_stem}.three-tier.json"))
            )?),
            crate::json::escape_string(&path_to_string(
                &root.join(format!("{report_stem}.three-tier.md"))
            )?)
        ));
        json.push_str("}}");
    }
    Ok(json)
}

#[cfg(feature = "amari")]
fn render_three_tier_markdown_with_links(
    report: &ThreeTierVerificationReport,
    report_stem: &str,
    root: &Path,
) -> io::Result<String> {
    let mut markdown = report.to_markdown();
    markdown.push_str("\nReport files:\n");
    markdown.push_str(&format!(
        "- Schema version: `{}`\n",
        VERIFICATION_SIDECAR_SCHEMA_VERSION
    ));
    markdown.push_str(&format!(
        "- JSON: `{}`\n",
        path_to_string(&root.join(format!("{report_stem}.three-tier.json")))?
    ));
    markdown.push_str(&format!(
        "- Markdown: `{}`\n",
        path_to_string(&root.join(format!("{report_stem}.three-tier.md")))?
    ));
    Ok(markdown)
}

fn write_lean_manifest_with_report_links(
    manifest_path: &str,
    manifest: &crate::artifact::LeanManifest,
    files: &ReportFiles,
) -> io::Result<()> {
    let manifest = manifest.clone().with_report_files({
        let report_files =
            LeanManifestReportFiles::new(files.json_path.clone(), files.markdown_path.clone());
        match &files.lean_diagnostics_json_path {
            Some(path) => report_files.with_lean_diagnostics_json_path(path.clone()),
            None => report_files,
        }
    });
    fs::write(manifest_path, manifest.to_json())
}

/// Render the Lean diagnostics sidecar as a construction-time snapshot of the
/// stored report diagnostics; it is not a claimed live view after transcript
/// mutation (use the report renderers for current diagnostics).
fn render_lean_diagnostics_json(report: &VerificationReport) -> String {
    let module = match &report.lean_module {
        Some(module) => module,
        None => return "null".into(),
    };

    let obligation_entries = report
        .obligations
        .iter()
        .filter(|obligation| {
            obligation.lean_theorem_ref.is_some() || !obligation.lean_diagnostics.is_empty()
        })
        .map(|obligation| {
            let diagnostics = obligation
                .lean_diagnostics
                .iter()
                .map(|diagnostic| format!("\"{}\"", crate::json::escape_string(diagnostic)))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"obligation_name\":\"{}\",\"theorem_ref\":{},\"diagnostics\":[{}]}}",
                crate::json::escape_string(&obligation.obligation_name),
                obligation
                    .lean_theorem_ref
                    .as_ref()
                    .map(|theorem_ref| format!("\"{}\"", crate::json::escape_string(theorem_ref)))
                    .unwrap_or_else(|| "null".into()),
                diagnostics
            )
        })
        .collect::<Vec<_>>()
        .join(",");

    let module_diagnostics = module
        .diagnostics
        .iter()
        .map(|diagnostic| format!("\"{}\"", crate::json::escape_string(diagnostic)))
        .collect::<Vec<_>>()
        .join(",");
    let theorem_failures = module
        .theorem_failures
        .iter()
        .map(|failure| format!("\"{}\"", crate::json::escape_string(failure)))
        .collect::<Vec<_>>()
        .join(",");

    format!(
        "{{\"schema_version\":\"{}\",\"module_name\":\"{}\",\"module_diagnostics\":[{}],\"theorem_failures\":[{}],\"obligations\":[{}]}}",
        VERIFICATION_SIDECAR_SCHEMA_VERSION,
        crate::json::escape_string(&module.module_name),
        module_diagnostics,
        theorem_failures,
        obligation_entries
    )
}

fn path_to_string(path: &Path) -> io::Result<String> {
    path.to_str().map(String::from).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("session report path is not valid UTF-8: {path:?}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(unix, feature = "amari"))]
    use crate::fixture;
    use crate::{ExecutionStatus, Origin, Sort};
    #[cfg(unix)]
    use crate::{Obligation, SymbolDeclaration, Term, VerificationTier};
    #[cfg(feature = "amari")]
    use crate::{StatisticalBound, verify_rare_event};
    #[cfg(any(unix, feature = "amari"))]
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[cfg(any(unix, feature = "amari"))]
    static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

    #[cfg(any(unix, feature = "amari"))]
    fn temp_dir(label: &str) -> fixture::OwnedFixtureDir {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let base = std::env::temp_dir();
        fixture::claim_unique("session", |attempt| {
            let legacy = format!("karpal_verify_session_{label}_{pid}_{id}");
            base.join(fixture::candidate_name(&legacy, attempt))
        })
    }

    fn sample_session(root: &Path) -> VerificationSession {
        let bundle = ObligationBundle::monoid(
            "sum_monoid",
            Origin::new("karpal-core", "Monoid for Sum<i32>"),
            Sort::Int,
            "combine",
            "e",
        );
        VerificationSession::new(bundle, ArtifactLayout::new(root), "KarpalVerify")
    }

    #[cfg(unix)]
    fn write_tool(dir: &Path, name: &str, body: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        fs::create_dir_all(dir).expect("fixture tool dir");
        let path = dir.join(name);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
            ),
        )
        .expect("fixture tool write");
        let mut permissions = fs::metadata(&path).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).expect("chmod");
        path
    }

    #[cfg(unix)]
    fn fixture_session(root: &Path) -> VerificationSession {
        let tools = root.join("fixture-tools");
        let smt_tool = write_tool(
            &tools,
            "smt-tool.sh",
            "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
        );
        let lean_tool = write_tool(
            &tools,
            "lean-tool.sh",
            "cat \"$1\" >/dev/null || exit $?\nprintf '%s\\n' '{\"severity\":\"warning\",\"message\":\"unsolved goals in theorem associativity\"}'\nexit 0\n",
        );
        sample_session(root)
            .with_smt_config(SmtConfig::new(smt_tool.to_str().expect("utf8")))
            .with_lean_config(LeanConfig::new(lean_tool.to_str().expect("utf8")))
    }

    #[cfg(unix)]
    fn assert_fixture_session_report(report: &crate::VerificationReport, context: &str) {
        let expected_lean =
            "{\"severity\":\"warning\",\"message\":\"unsolved goals in theorem associativity\"}\n";
        crate::execution::assert_report_execution(
            report,
            &crate::execution::ReportOracle::fixture_success()
                .require_kani_rows(false)
                .require_lean_module(true)
                .with_lean(crate::execution::LeanExpectation::exact(expected_lean).trusted(true)),
            context,
        );
    }

    #[test]
    fn dry_run_report_orchestrates_artifacts_and_report() {
        let session = sample_session(Path::new("target/karpal-verify-session-dry-run"));
        let report = session
            .dry_run_report()
            .expect("dry run artifacts should be created");

        assert_eq!(report.obligation_count(), 3);
        assert_eq!(report.root, "target/karpal-verify-session-dry-run");
        assert!(
            report
                .obligations
                .iter()
                .all(|entry| entry.status() == Some(ExecutionStatus::DryRun))
        );
    }

    #[cfg(unix)]
    #[test]
    fn verify_report_builds_artifacts_runs_plans_and_returns_report() {
        let temp = temp_dir("report");
        let session = fixture_session(&temp);
        let report = session
            .verify_report(&LocalProcessRunner::new())
            .expect("session verification should succeed");
        assert_fixture_session_report(&report, "session verify report control");
        assert!(report.is_success());
        assert!(temp.join("smt").exists());
        assert!(temp.join("lean").exists());
        assert_eq!(
            report
                .lean_module
                .as_ref()
                .map(|module| module.theorem_failures.clone()),
            Some(vec!["«KarpalVerify».«associativity»".into()])
        );
    }

    #[cfg(unix)]
    #[test]
    fn verify_with_ci_outputs_writes_reports_beside_artifacts() {
        let temp = temp_dir("ci-output");
        let output = fixture_session(&temp)
            .with_report_stem("summary")
            .verify_with_ci_outputs(&LocalProcessRunner::new())
            .expect("ci outputs should be written");
        assert_fixture_session_report(&output.report, "session ci outputs control");

        assert!(output.report.is_success());
        assert!(Path::new(&output.report_files.json_path).exists());
        assert!(Path::new(&output.report_files.markdown_path).exists());
        assert!(
            Path::new(
                output
                    .report_files
                    .lean_diagnostics_json_path
                    .as_deref()
                    .expect("lean diagnostics sidecar should be written")
            )
            .exists()
        );
        assert!(
            Path::new(
                output
                    .report_files
                    .lean_manifest_path
                    .as_deref()
                    .expect("lean manifest path should be recorded")
            )
            .exists()
        );
        assert!(output.report_files.json_path.ends_with("summary.json"));
        assert!(output.report_files.markdown_path.ends_with("summary.md"));
        #[cfg(not(feature = "amari"))]
        {
            assert!(output.report_files.three_tier_json_path.is_none());
            assert!(output.report_files.three_tier_markdown_path.is_none());
        }
        assert!(
            output
                .report_files
                .lean_diagnostics_json_path
                .as_deref()
                .unwrap()
                .ends_with("summary.lean-diagnostics.json")
        );
        assert!(
            output
                .report_files
                .lean_manifest_path
                .as_deref()
                .unwrap()
                .ends_with("lean/KarpalVerify.manifest.json")
        );

        let json = fs::read_to_string(&output.report_files.json_path)
            .expect("summary json should be readable");
        let markdown = fs::read_to_string(&output.report_files.markdown_path)
            .expect("summary markdown should be readable");
        let sidecar = fs::read_to_string(
            output
                .report_files
                .lean_diagnostics_json_path
                .as_deref()
                .expect("lean diagnostics sidecar path should be present"),
        )
        .expect("lean diagnostics sidecar should be readable");
        let manifest = fs::read_to_string(
            output
                .report_files
                .lean_manifest_path
                .as_deref()
                .expect("lean manifest path should be present"),
        )
        .expect("lean manifest should be readable");
        assert!(json.contains("\"schema_version\":\"1\""));
        assert!(json.contains("\"report_files\""));
        assert!(json.contains("\"lean_manifest_path\""));
        assert!(json.contains("\"lean_diagnostics_json_path\""));
        assert!(json.contains("\"schema_version\":\"1\",\"json_path\""));
        assert!(markdown.contains("Report files:"));
        assert!(markdown.contains("Schema version: `1`"));
        assert!(markdown.contains("Lean diagnostics JSON"));
        assert!(markdown.contains("Lean manifest"));
        assert!(sidecar.contains("\"schema_version\":\"1\""));
        assert!(manifest.contains("\"schema_version\":\"1\""));
        assert!(manifest.contains("\"report_files\""));
        assert!(manifest.contains("\"json_path\""));
        assert!(manifest.contains("\"markdown_path\""));
        assert!(manifest.contains("\"lean_diagnostics_json_path\""));
    }

    #[cfg(feature = "amari")]
    #[test]
    fn verify_with_ci_outputs_writes_three_tier_sidecars_when_statistical_evidence_exists() {
        let temp = temp_dir("three-tier");
        let bundle = sample_session(&temp).bundle().clone();
        let statistical = verify_rare_event(
            &bundle.obligations()[0],
            &StatisticalBound::new(0.05).with_samples(128),
            || false,
        );

        let output = sample_session(&temp)
            .with_report_stem("summary")
            .with_statistical_verification(statistical)
            .verify_with_ci_outputs(&DryRunner)
            .expect("ci outputs should be written");

        let three_tier_json_path = output
            .report_files
            .three_tier_json_path
            .as_deref()
            .expect("three-tier json should be written");
        let three_tier_markdown_path = output
            .report_files
            .three_tier_markdown_path
            .as_deref()
            .expect("three-tier markdown should be written");
        assert!(Path::new(three_tier_json_path).exists());
        assert!(Path::new(three_tier_markdown_path).exists());
        assert!(three_tier_json_path.ends_with("summary.three-tier.json"));
        assert!(three_tier_markdown_path.ends_with("summary.three-tier.md"));

        let json = fs::read_to_string(three_tier_json_path).expect("three-tier json readable");
        let markdown =
            fs::read_to_string(three_tier_markdown_path).expect("three-tier markdown readable");
        let main_json =
            fs::read_to_string(&output.report_files.json_path).expect("main report json readable");
        let main_markdown = fs::read_to_string(&output.report_files.markdown_path)
            .expect("main report markdown readable");

        assert!(json.contains("\"impossible_count\":1"));
        assert!(json.contains("\"external_count\":2"));
        assert!(json.contains("\"report_files\""));
        assert!(markdown.contains("Three-Tier Verification Report"));
        assert!(markdown.contains("Schema version: `1`"));
        assert!(main_json.contains("\"three_tier_json_path\""));
        assert!(main_json.contains("\"three_tier_markdown_path\""));
        assert!(main_markdown.contains("Three-tier JSON"));
        assert!(main_markdown.contains("Three-tier Markdown"));
    }

    #[cfg(unix)]
    #[test]
    fn defined_kani_ci_json_and_manifest_files_keep_success() {
        let temp = temp_dir("defined-kani-ci");
        let tools = temp.join("fixture-tools");
        let smt_tool = write_tool(
            &tools,
            "smt-tool.sh",
            "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
        );
        let lean_tool = write_tool(
            &tools,
            "lean-tool.sh",
            "cat \"$1\" >/dev/null || exit $?\nexit 0\n",
        );
        let kani_tool = write_tool(
            &tools,
            "kani-tool.sh",
            "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
        );
        let defined = ObligationBundle::new("defined_kani", Origin::new("karpal-core", "Defined"))
            .with(
                Obligation::for_property::<karpal_proof::IsAssociative>(
                    "defined_row",
                    Origin::new("karpal-core", "Defined"),
                    VerificationTier::External,
                    Term::eq(Term::app("k", []), Term::int(1)),
                )
                .with_symbol(SymbolDeclaration::constant_defined(
                    "k",
                    Sort::Int,
                    Term::int(1),
                )),
            );
        let mut artifacts = write_bundle_artifacts(
            &defined,
            &ArtifactLayout::new(temp.join("artifacts")),
            "KarpalVerify",
            &SmtConfig::new(smt_tool.to_str().expect("utf8")),
            &LeanConfig::new(lean_tool.to_str().expect("utf8")),
        )
        .expect("defined artifacts should be written");
        for plan in &mut artifacts.plans {
            if plan.kind == crate::CommandKind::Kani {
                plan.executable = kani_tool.to_str().expect("utf8").into();
            }
        }
        let report = execute_report(&defined, &artifacts, &LocalProcessRunner::new());
        crate::execution::assert_report_execution(
            &report,
            &crate::execution::ReportOracle::fixture_success()
                .require_kani_rows(true)
                .require_lean_module(true)
                .trusted(true),
            "session defined Kani control",
        );
        assert!(
            report.is_success(),
            "defined Kani fixture should succeed: {:?}",
            report.failed_backend_details()
        );
        #[cfg(feature = "amari")]
        let files = write_report_files(
            temp.join("ci"),
            "summary",
            &defined,
            &report,
            artifacts.lean_manifest.as_ref(),
            &[],
        )
        .expect("CI files should be written");
        #[cfg(not(feature = "amari"))]
        let files = write_report_files(
            temp.join("ci"),
            "summary",
            &defined,
            &report,
            artifacts.lean_manifest.as_ref(),
        )
        .expect("CI files should be written");

        let json_text = fs::read_to_string(&files.json_path).expect("CI JSON file readable");
        let json: serde_json::Value =
            serde_json::from_str(&json_text).expect("CI JSON file parses");
        assert_eq!(
            json["obligations"][0]["kani"]["status"], "success",
            "defined Kani success must be rendered in the CI JSON file: {json_text}"
        );
        assert_eq!(json["obligations"][0]["kani"]["trusted"], true);
        let manifest_path = files
            .lean_manifest_path
            .as_deref()
            .expect("manifest file path should be present");
        let manifest_text = fs::read_to_string(manifest_path).expect("manifest file readable");
        let manifest: serde_json::Value =
            serde_json::from_str(&manifest_text).expect("manifest file parses");
        assert_eq!(manifest["module_name"], "KarpalVerify");
        assert!(manifest["report_files"]["json_path"].is_string());
        assert!(files.json_path.ends_with("summary.json"));
    }
}
