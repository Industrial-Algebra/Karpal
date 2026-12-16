// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use crate::{
    CommandKind, InvocationError, InvocationPlan, KaniConfig, LeanConfig, LeanDriver, LeanExport,
    LeanProject, ObligationBundle, ObligationError, SmtConfig, command::PlanBinding,
    export_kani_bundle, export_lean_bundle_structured, export_smt_bundle, hash::sha256_hex,
    trust::obligation_digest,
};

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{
    fs,
    path::{Path, PathBuf},
    string::String,
    vec::Vec,
};

/// Errors from creating or writing a verification artifact batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactError {
    /// The artifact root is not valid UTF-8; identity-bearing paths are never
    /// converted lossily, so two distinct roots cannot collide.
    NonUtf8Root,
    /// An artifact subdirectory is not valid UTF-8.
    NonUtf8Dir { field: &'static str },
    /// An artifact record path is not valid UTF-8.
    NonUtf8Path { path: PathBuf },
    /// An invocation plan could not represent a path.
    Invocation(InvocationError),
    /// The obligation bundle failed validation before any artifact was written.
    Invalid(ObligationError),
    /// A Lean module name is not exactly one path component.
    InvalidModuleName(String),
    /// Filesystem failure while writing artifacts.
    Io(String),
}

impl core::fmt::Display for ArtifactError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NonUtf8Root => write!(f, "artifact root is not valid UTF-8"),
            Self::NonUtf8Dir { field } => {
                write!(f, "artifact {field} is not valid UTF-8")
            }
            Self::NonUtf8Path { path } => {
                write!(f, "artifact path is not valid UTF-8: {path:?}")
            }
            Self::Invocation(error) => write!(f, "{error}"),
            Self::Invalid(error) => write!(f, "invalid obligation bundle: {error}"),
            Self::InvalidModuleName(name) => {
                write!(
                    f,
                    "invalid Lean module name `{name}`: expected one path component"
                )
            }
            Self::Io(message) => write!(f, "artifact I/O error: {message}"),
        }
    }
}

impl std::error::Error for ArtifactError {}

impl From<std::io::Error> for ArtifactError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

impl From<InvocationError> for ArtifactError {
    fn from(error: InvocationError) -> Self {
        Self::Invocation(error)
    }
}

/// Schema version for serialized Lean manifest JSON.
pub const LEAN_MANIFEST_SCHEMA_VERSION: &str = "1";

/// Backend kind for a written verification artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArtifactKind {
    Smt,
    Lean,
    Kani,
}

/// Written artifact metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactRecord {
    pub id: Option<usize>,
    pub name: String,
    pub path: String,
    pub kind: ArtifactKind,
}

/// Report file links attached back onto a generated Lean manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanManifestReportFiles {
    pub schema_version: String,
    pub json_path: String,
    pub markdown_path: String,
    pub lean_diagnostics_json_path: Option<String>,
}

/// Lean package metadata serialized into the generated manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanManifestProject {
    pub package_name: String,
    pub toolchain: String,
    pub requires_mathlib: bool,
}

/// Lean import alias metadata serialized into the generated manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanManifestAlias {
    pub alias: String,
    pub target: String,
}

/// Lean prelude metadata serialized into the generated manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanManifestPrelude {
    pub imports: Vec<String>,
    pub aliases: Vec<LeanManifestAlias>,
}

/// Lean theorem metadata serialized into the generated manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanManifestTheorem {
    pub obligation_name: String,
    pub theorem_name: String,
    pub witness_ref: String,
    pub declaration_start_line: usize,
    pub declaration_end_line: usize,
}

/// Typed manifest model for generated Lean verification artifacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanManifest {
    pub schema_version: String,
    pub module_name: String,
    pub project: LeanManifestProject,
    pub prelude: LeanManifestPrelude,
    pub theorems: Vec<LeanManifestTheorem>,
    pub report_files: Option<LeanManifestReportFiles>,
}

/// Result of preparing or writing a verification batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactBatch {
    pub root: String,
    pub records: Vec<ArtifactRecord>,
    pub plans: Vec<InvocationPlan>,
    pub lean_export: Option<LeanExport>,
    pub lean_project: Option<LeanProject>,
    pub lean_manifest: Option<LeanManifest>,
}

impl ArtifactBatch {
    pub fn record(&self, kind: ArtifactKind, id: usize) -> Option<&ArtifactRecord> {
        self.records
            .iter()
            .find(|record| record.kind == kind && record.id == Some(id))
    }

    pub fn plan(&self, kind: crate::CommandKind, id: usize) -> Option<&InvocationPlan> {
        self.plans
            .iter()
            .find(|plan| plan.kind == kind && plan.obligation_id == Some(id))
    }
}

#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub struct ArtifactLayout {
    pub root: PathBuf,
    pub smt_dir: PathBuf,
    pub lean_dir: PathBuf,
    pub kani_dir: PathBuf,
}

#[cfg(feature = "std")]
impl ArtifactLayout {
    pub fn new(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref().to_path_buf();
        Self {
            smt_dir: root.join("smt"),
            lean_dir: root.join("lean"),
            kani_dir: root.join("kani"),
            root,
        }
    }

    /// Validate that every layout directory is representable as UTF-8.
    pub fn validate(&self) -> Result<(), ArtifactError> {
        if self.root.to_str().is_none() {
            return Err(ArtifactError::NonUtf8Root);
        }
        for (field, path) in [
            ("smt_dir", &self.smt_dir),
            ("lean_dir", &self.lean_dir),
            ("kani_dir", &self.kani_dir),
        ] {
            if path.to_str().is_none() {
                return Err(ArtifactError::NonUtf8Dir { field });
            }
        }
        Ok(())
    }
}

impl LeanManifestReportFiles {
    pub fn new(json_path: impl Into<String>, markdown_path: impl Into<String>) -> Self {
        Self {
            schema_version: LEAN_MANIFEST_SCHEMA_VERSION.into(),
            json_path: json_path.into(),
            markdown_path: markdown_path.into(),
            lean_diagnostics_json_path: None,
        }
    }

    pub fn with_lean_diagnostics_json_path(mut self, path: impl Into<String>) -> Self {
        self.lean_diagnostics_json_path = Some(path.into());
        self
    }
}

impl LeanManifest {
    pub fn from_export(export: &LeanExport, project: &LeanProject) -> Self {
        Self {
            schema_version: LEAN_MANIFEST_SCHEMA_VERSION.into(),
            module_name: export.module_name.clone(),
            project: LeanManifestProject {
                package_name: project.package_name.clone(),
                toolchain: project.toolchain.clone(),
                requires_mathlib: project.requires_mathlib,
            },
            prelude: LeanManifestPrelude {
                imports: export
                    .prelude
                    .imports
                    .iter()
                    .map(|import| import.module.clone())
                    .collect(),
                aliases: export
                    .prelude
                    .aliases
                    .iter()
                    .map(|alias| LeanManifestAlias {
                        alias: alias.alias.clone(),
                        target: alias.target.clone(),
                    })
                    .collect(),
            },
            theorems: export
                .theorems
                .iter()
                .map(|theorem| LeanManifestTheorem {
                    obligation_name: theorem.obligation_name.clone(),
                    theorem_name: theorem.theorem_name.clone(),
                    witness_ref: theorem.witness_ref(&export.module_name),
                    declaration_start_line: theorem.declaration_start_line,
                    declaration_end_line: theorem.declaration_end_line,
                })
                .collect(),
            report_files: None,
        }
    }

    pub fn with_report_files(mut self, report_files: LeanManifestReportFiles) -> Self {
        self.report_files = Some(report_files);
        self
    }

    pub fn to_json(&self) -> String {
        let import_entries = self
            .prelude
            .imports
            .iter()
            .map(|import| format!("\"{}\"", crate::json::escape_string(import)))
            .collect::<Vec<_>>()
            .join(",");

        let alias_entries = self
            .prelude
            .aliases
            .iter()
            .map(|alias| {
                format!(
                    "{{\"alias\":\"{}\",\"target\":\"{}\"}}",
                    crate::json::escape_string(&alias.alias),
                    crate::json::escape_string(&alias.target)
                )
            })
            .collect::<Vec<_>>()
            .join(",");

        let theorem_entries = self
            .theorems
            .iter()
            .map(|theorem| {
                format!(
                    "{{\"obligation_name\":\"{}\",\"theorem_name\":\"{}\",\"witness_ref\":\"{}\",\"declaration_start_line\":{},\"declaration_end_line\":{}}}",
                    crate::json::escape_string(&theorem.obligation_name),
                    crate::json::escape_string(&theorem.theorem_name),
                    crate::json::escape_string(&theorem.witness_ref),
                    theorem.declaration_start_line,
                    theorem.declaration_end_line
                )
            })
            .collect::<Vec<_>>()
            .join(",");

        let report_files = self
            .report_files
            .as_ref()
            .map(|report_files| {
                let mut json = format!(
                    "\"report_files\":{{\"schema_version\":\"{}\",\"json_path\":\"{}\",\"markdown_path\":\"{}\"",
                    crate::json::escape_string(&report_files.schema_version),
                    crate::json::escape_string(&report_files.json_path),
                    crate::json::escape_string(&report_files.markdown_path)
                );
                if let Some(path) = &report_files.lean_diagnostics_json_path {
                    json.push_str(&format!(
                        ",\"lean_diagnostics_json_path\":\"{}\"",
                        crate::json::escape_string(path)
                    ));
                }
                json.push('}');
                json
            })
            .unwrap_or_default();

        let mut json = format!(
            "{{\"schema_version\":\"{}\",\"module_name\":\"{}\",\"project\":{{\"package_name\":\"{}\",\"toolchain\":\"{}\",\"requires_mathlib\":{}}},\"prelude\":{{\"imports\":[{}],\"aliases\":[{}]}},\"theorems\":[{}]",
            crate::json::escape_string(&self.schema_version),
            crate::json::escape_string(&self.module_name),
            crate::json::escape_string(&self.project.package_name),
            crate::json::escape_string(&self.project.toolchain),
            self.project.requires_mathlib,
            import_entries,
            alias_entries,
            theorem_entries
        );
        if !report_files.is_empty() {
            json.push(',');
            json.push_str(&report_files);
        }
        json.push('}');
        json
    }
}

#[cfg(feature = "std")]
pub fn write_bundle_artifacts(
    bundle: &ObligationBundle,
    layout: &ArtifactLayout,
    lean_module_name: &str,
    smt: &SmtConfig,
    lean: &LeanConfig,
) -> Result<ArtifactBatch, ArtifactError> {
    bundle.validate().map_err(ArtifactError::Invalid)?;
    layout.validate()?;
    validate_lean_module_name(lean_module_name)?;
    fs::create_dir_all(&layout.smt_dir)?;
    fs::create_dir_all(&layout.lean_dir)?;
    fs::create_dir_all(&layout.kani_dir)?;

    let mut records = Vec::new();
    let mut plans = Vec::new();
    let kani = KaniConfig::default();

    for (id, (name, script)) in export_smt_bundle(bundle)
        .map_err(ArtifactError::Invalid)?
        .into_iter()
        .enumerate()
    {
        let sanitized = sanitize_file_name(&name);
        let path = layout.smt_dir.join(format!("{id:04}-{sanitized}.smt2"));
        fs::write(&path, &script)?;
        let obligation = bundle.obligations().get(id).ok_or_else(|| {
            ArtifactError::Invalid(ObligationError::UnsupportedExport {
                backend: "artifact",
                reason: format!("exported SMT script {id} has no obligation in the bundle"),
            })
        })?;
        let binding = PlanBinding::for_statement(
            CommandKind::Smt,
            id,
            obligation_digest(obligation),
            vec![sha256_hex(script.as_bytes())],
        );
        plans.push(
            InvocationPlan::smt(smt, &path)?
                .with_obligation_id(id)
                .bound(binding),
        );
        records.push(ArtifactRecord {
            id: Some(id),
            name,
            path: path_to_string(&path)?,
            kind: ArtifactKind::Smt,
        });
    }

    for (id, harness) in export_kani_bundle(bundle)
        .map_err(ArtifactError::Invalid)?
        .into_iter()
        .enumerate()
    {
        let sanitized = sanitize_file_name(&harness.harness_name);
        let path = layout.kani_dir.join(format!("{id:04}-{sanitized}.rs"));
        fs::write(&path, &harness.source)?;
        let obligation = bundle.obligations().get(id).ok_or_else(|| {
            ArtifactError::Invalid(ObligationError::UnsupportedExport {
                backend: "artifact",
                reason: format!("exported Kani harness {id} has no obligation in the bundle"),
            })
        })?;
        let binding = PlanBinding::for_statement(
            CommandKind::Kani,
            id,
            obligation_digest(obligation),
            vec![sha256_hex(harness.source.as_bytes())],
        );
        plans.push(
            InvocationPlan::kani(&kani, &path, &harness.harness_name)?
                .with_obligation_id(id)
                .bound(binding),
        );
        records.push(ArtifactRecord {
            id: Some(id),
            name: format!("{}_kani", harness.obligation_name),
            path: path_to_string(&path)?,
            kind: ArtifactKind::Kani,
        });
    }

    let lean_export =
        export_lean_bundle_structured(lean_module_name, bundle).map_err(ArtifactError::Invalid)?;
    let lean_project = lean_export.project();
    let lean_manifest = LeanManifest::from_export(&lean_export, &lean_project);
    let lean_path = layout.lean_dir.join(format!("{lean_module_name}.lean"));
    let lean_plan = InvocationPlan::lean(lean, &lean_path)?;
    fs::write(&lean_path, &lean_export.source)?;
    records.push(ArtifactRecord {
        id: None,
        name: lean_module_name.into(),
        path: path_to_string(&lean_path)?,
        kind: ArtifactKind::Lean,
    });

    let manifest_path = layout
        .lean_dir
        .join(format!("{lean_module_name}.manifest.json"));
    fs::write(&manifest_path, lean_manifest.to_json())?;
    records.push(ArtifactRecord {
        id: None,
        name: format!("{lean_module_name}_manifest"),
        path: path_to_string(&manifest_path)?,
        kind: ArtifactKind::Lean,
    });

    let lakefile_path = layout.root.join("lakefile.lean");
    fs::write(&lakefile_path, lean_project.render_lakefile()).map_err(|error| {
        ArtifactError::Io(format!(
            "cannot write project input {}: {error}",
            lakefile_path.display()
        ))
    })?;
    records.push(ArtifactRecord {
        id: None,
        name: "lakefile".into(),
        path: path_to_string(&lakefile_path)?,
        kind: ArtifactKind::Lean,
    });

    let toolchain_path = layout.root.join("lean-toolchain");
    fs::write(&toolchain_path, lean_project.render_toolchain()).map_err(|error| {
        ArtifactError::Io(format!(
            "cannot write project input {}: {error}",
            toolchain_path.display()
        ))
    })?;
    records.push(ArtifactRecord {
        id: None,
        name: "lean_toolchain".into(),
        path: path_to_string(&toolchain_path)?,
        kind: ArtifactKind::Lean,
    });

    let module_digest = sha256_hex(lean_export.source.as_bytes());
    let input_digests = match lean.driver {
        LeanDriver::Direct => vec![module_digest],
        LeanDriver::LakeEnv => {
            let lakefile_bytes = fs::read(&lakefile_path).map_err(|error| {
                ArtifactError::Io(format!(
                    "cannot read project input {}: {error}",
                    lakefile_path.display()
                ))
            })?;
            let toolchain_bytes = fs::read(&toolchain_path).map_err(|error| {
                ArtifactError::Io(format!(
                    "cannot read project input {}: {error}",
                    toolchain_path.display()
                ))
            })?;
            vec![
                module_digest,
                sha256_hex(&lakefile_bytes),
                sha256_hex(&toolchain_bytes),
            ]
        }
        LeanDriver::LakeBuild => {
            return Err(ArtifactError::Invocation(
                InvocationError::UnsupportedDriver {
                    driver: "LakeBuild",
                    reason: "the runner cannot bind a project build to one module; use LakeEnv or Direct",
                },
            ));
        }
    };
    let theorem_digests = bundle
        .obligations()
        .iter()
        .map(obligation_digest)
        .collect::<Vec<_>>();
    plans.push(lean_plan.bound(PlanBinding::for_module(input_digests, theorem_digests)));

    Ok(ArtifactBatch {
        root: path_to_string(&layout.root)?,
        records,
        plans,
        lean_export: Some(lean_export),
        lean_project: Some(lean_project),
        lean_manifest: Some(lean_manifest),
    })
}

#[cfg(feature = "std")]
pub fn dry_run_bundle_artifacts(
    bundle: &ObligationBundle,
    layout: &ArtifactLayout,
    lean_module_name: &str,
    smt: &SmtConfig,
    lean: &LeanConfig,
) -> Result<ArtifactBatch, ArtifactError> {
    bundle.validate().map_err(ArtifactError::Invalid)?;
    layout.validate()?;
    validate_lean_module_name(lean_module_name)?;
    let mut records = Vec::new();
    let mut plans = Vec::new();
    let kani = KaniConfig::default();

    for (id, (name, script)) in export_smt_bundle(bundle)
        .map_err(ArtifactError::Invalid)?
        .into_iter()
        .enumerate()
    {
        let sanitized = sanitize_file_name(&name);
        let path = layout.smt_dir.join(format!("{id:04}-{sanitized}.smt2"));
        let obligation = bundle.obligations().get(id).ok_or_else(|| {
            ArtifactError::Invalid(ObligationError::UnsupportedExport {
                backend: "artifact",
                reason: format!("exported SMT script {id} has no obligation in the bundle"),
            })
        })?;
        let binding = PlanBinding::for_statement(
            CommandKind::Smt,
            id,
            obligation_digest(obligation),
            vec![sha256_hex(script.as_bytes())],
        );
        plans.push(
            InvocationPlan::smt(smt, &path)?
                .with_obligation_id(id)
                .bound(binding),
        );
        records.push(ArtifactRecord {
            id: Some(id),
            name,
            path: path_to_string(&path)?,
            kind: ArtifactKind::Smt,
        });
    }

    for (id, harness) in export_kani_bundle(bundle)
        .map_err(ArtifactError::Invalid)?
        .into_iter()
        .enumerate()
    {
        let sanitized = sanitize_file_name(&harness.harness_name);
        let path = layout.kani_dir.join(format!("{id:04}-{sanitized}.rs"));
        let obligation = bundle.obligations().get(id).ok_or_else(|| {
            ArtifactError::Invalid(ObligationError::UnsupportedExport {
                backend: "artifact",
                reason: format!("exported Kani harness {id} has no obligation in the bundle"),
            })
        })?;
        let binding = PlanBinding::for_statement(
            CommandKind::Kani,
            id,
            obligation_digest(obligation),
            vec![sha256_hex(harness.source.as_bytes())],
        );
        plans.push(
            InvocationPlan::kani(&kani, &path, &harness.harness_name)?
                .with_obligation_id(id)
                .bound(binding),
        );
        records.push(ArtifactRecord {
            id: Some(id),
            name: format!("{}_kani", harness.obligation_name),
            path: path_to_string(&path)?,
            kind: ArtifactKind::Kani,
        });
    }

    let lean_export =
        export_lean_bundle_structured(lean_module_name, bundle).map_err(ArtifactError::Invalid)?;
    let lean_project = lean_export.project();
    let lean_manifest = LeanManifest::from_export(&lean_export, &lean_project);
    let lean_path = layout.lean_dir.join(format!("{lean_module_name}.lean"));
    let lean_plan = InvocationPlan::lean(lean, &lean_path)?;
    let theorem_digests = bundle
        .obligations()
        .iter()
        .map(obligation_digest)
        .collect::<Vec<_>>();
    let module_digest = sha256_hex(lean_export.source.as_bytes());
    let input_digests = match lean.driver {
        LeanDriver::Direct => vec![module_digest],
        LeanDriver::LakeEnv => vec![
            module_digest,
            sha256_hex(lean_project.render_lakefile().as_bytes()),
            sha256_hex(lean_project.render_toolchain().as_bytes()),
        ],
        LeanDriver::LakeBuild => {
            return Err(ArtifactError::Invocation(
                InvocationError::UnsupportedDriver {
                    driver: "LakeBuild",
                    reason: "the runner cannot bind a project build to one module; use LakeEnv or Direct",
                },
            ));
        }
    };
    plans.push(lean_plan.bound(PlanBinding::for_module(input_digests, theorem_digests)));
    records.push(ArtifactRecord {
        id: None,
        name: lean_module_name.into(),
        path: path_to_string(&lean_path)?,
        kind: ArtifactKind::Lean,
    });

    let manifest_path = layout
        .lean_dir
        .join(format!("{lean_module_name}.manifest.json"));
    records.push(ArtifactRecord {
        id: None,
        name: format!("{lean_module_name}_manifest"),
        path: path_to_string(&manifest_path)?,
        kind: ArtifactKind::Lean,
    });

    let lakefile_path = layout.root.join("lakefile.lean");
    records.push(ArtifactRecord {
        id: None,
        name: "lakefile".into(),
        path: path_to_string(&lakefile_path)?,
        kind: ArtifactKind::Lean,
    });

    let toolchain_path = layout.root.join("lean-toolchain");
    records.push(ArtifactRecord {
        id: None,
        name: "lean_toolchain".into(),
        path: path_to_string(&toolchain_path)?,
        kind: ArtifactKind::Lean,
    });

    Ok(ArtifactBatch {
        root: path_to_string(&layout.root)?,
        records,
        plans,
        lean_export: Some(lean_export),
        lean_project: Some(lean_project),
        lean_manifest: Some(lean_manifest),
    })
}

#[cfg(feature = "std")]
fn validate_lean_module_name(name: &str) -> Result<(), ArtifactError> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(std::path::MAIN_SEPARATOR)
    {
        Err(ArtifactError::InvalidModuleName(name.to_string()))
    } else {
        Ok(())
    }
}

fn sanitize_file_name(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(feature = "std")]
fn path_to_string(path: &Path) -> Result<String, ArtifactError> {
    path.to_str()
        .map(str::to_string)
        .ok_or_else(|| ArtifactError::NonUtf8Path {
            path: path.to_path_buf(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AlgebraicSignature, Origin, Sort};

    #[cfg(feature = "std")]
    #[test]
    fn dry_run_creates_expected_paths_and_plans() {
        let sig = AlgebraicSignature::monoid(Sort::Int, "combine", "e");
        let bundle =
            ObligationBundle::monoid_in("sum", Origin::new("karpal-core", "Sum<i32>"), &sig)
                .expect("roles should resolve");
        let layout = ArtifactLayout::new("target/karpal-verify-test");
        let batch = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default().with_driver(crate::LeanDriver::LakeEnv),
        )
        .expect("dry run artifacts should be created");

        assert_eq!(batch.records.len(), 10);
        assert_eq!(batch.plans.len(), 7);
        assert!(
            batch
                .records
                .iter()
                .any(|r| r.path.ends_with("kani/0000-associativity.rs"))
        );
        assert!(
            batch
                .plans
                .iter()
                .any(|plan| plan.kind == crate::CommandKind::Kani)
        );
        assert!(
            batch
                .records
                .iter()
                .any(|r| r.path.ends_with("KarpalVerify.lean"))
        );
        assert!(
            batch
                .records
                .iter()
                .any(|r| r.path.ends_with("KarpalVerify.manifest.json"))
        );
        assert_eq!(
            batch.lean_export.as_ref().unwrap().module_name,
            "KarpalVerify"
        );
        assert_eq!(
            batch.lean_project.as_ref().unwrap().package_name,
            "karpalverify"
        );
        assert_eq!(
            batch.lean_manifest.as_ref().unwrap().schema_version,
            LEAN_MANIFEST_SCHEMA_VERSION
        );
        assert_eq!(
            batch.lean_manifest.as_ref().unwrap().module_name,
            "KarpalVerify"
        );
        assert!(
            batch
                .records
                .iter()
                .any(|r| r.path.ends_with("lakefile.lean"))
        );
        assert!(
            batch
                .records
                .iter()
                .any(|r| r.path.ends_with("lean-toolchain"))
        );
        assert!(
            batch
                .plans
                .iter()
                .any(|plan| plan.kind == crate::CommandKind::Lean && plan.executable == "lake")
        );
    }

    #[cfg(feature = "std")]
    #[test]
    fn write_bundle_artifacts_writes_files() {
        let sig = AlgebraicSignature::semigroup(Sort::Int, "combine");
        let bundle =
            ObligationBundle::semigroup_in("sum", Origin::new("karpal-core", "Sum<i32>"), &sig)
                .expect("roles should resolve");
        let temp = std::env::temp_dir().join("karpal_verify_artifacts_test");
        if temp.exists() {
            let _ = fs::remove_dir_all(&temp);
        }
        let layout = ArtifactLayout::new(&temp);

        let batch = write_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        )
        .expect("artifact write should succeed");

        assert!(
            batch
                .records
                .iter()
                .all(|record| Path::new(&record.path).exists())
        );
        assert!(batch.lean_export.is_some());
        assert!(batch.lean_project.is_some());
        assert!(batch.lean_manifest.is_some());
        let manifest = fs::read_to_string(temp.join("lean").join("KarpalVerify.manifest.json"))
            .expect("lean manifest should be readable");
        assert!(manifest.contains("\"schema_version\":\"1\""));
        assert!(temp.join("lakefile.lean").exists());
        assert!(temp.join("lean-toolchain").exists());

        let _ = fs::remove_dir_all(&temp);
    }
}
