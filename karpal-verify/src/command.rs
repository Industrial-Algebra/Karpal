// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
#[cfg(feature = "std")]
use std::{
    path::{Path, PathBuf},
    string::String,
    vec::Vec,
};

/// External prover backend command kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    Smt,
    Lean,
    Kani,
}

/// Error building an invocation plan from paths the library cannot represent.
#[cfg(feature = "std")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvocationError {
    NonUtf8Path {
        role: &'static str,
        path: PathBuf,
    },
    UnsupportedDriver {
        driver: &'static str,
        reason: &'static str,
    },
    UnsupportedArguments {
        reason: String,
    },
}

#[cfg(feature = "std")]
impl core::fmt::Display for InvocationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NonUtf8Path { role, path } => {
                write!(f, "verification {role} is not valid UTF-8: {path:?}")
            }
            Self::UnsupportedDriver { driver, reason } => {
                write!(f, "unsupported driver {driver}: {reason}")
            }
            Self::UnsupportedArguments { reason } => {
                write!(f, "unsupported invocation: {reason}")
            }
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for InvocationError {}

/// Command-line configuration for an SMT solver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtConfig {
    pub executable: String,
    pub args: Vec<String>,
}

impl Default for SmtConfig {
    fn default() -> Self {
        Self {
            executable: "z3".into(),
            args: vec!["-smt2".into()],
        }
    }
}

impl SmtConfig {
    pub fn new(executable: impl Into<String>) -> Self {
        Self {
            executable: executable.into(),
            args: Vec::new(),
        }
    }

    pub fn with_arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }
}

/// How Lean verification should be executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeanDriver {
    Direct,
    LakeEnv,
    LakeBuild,
}

/// Command-line configuration for Lean 4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeanConfig {
    pub executable: String,
    pub args: Vec<String>,
    pub driver: LeanDriver,
    pub lake_executable: String,
    pub lake_args: Vec<String>,
}

impl Default for LeanConfig {
    fn default() -> Self {
        Self {
            executable: "lean".into(),
            args: Vec::new(),
            driver: LeanDriver::Direct,
            lake_executable: "lake".into(),
            lake_args: Vec::new(),
        }
    }
}

impl LeanConfig {
    pub fn new(executable: impl Into<String>) -> Self {
        Self {
            executable: executable.into(),
            ..Self::default()
        }
    }

    pub fn with_arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn with_driver(mut self, driver: LeanDriver) -> Self {
        self.driver = driver;
        self
    }

    pub fn with_lake_executable(mut self, executable: impl Into<String>) -> Self {
        self.lake_executable = executable.into();
        self
    }

    pub fn with_lake_arg(mut self, arg: impl Into<String>) -> Self {
        self.lake_args.push(arg.into());
        self
    }
}

/// Command-line configuration for Kani bounded model checking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaniConfig {
    pub executable: String,
    pub args: Vec<String>,
}

impl Default for KaniConfig {
    fn default() -> Self {
        Self {
            executable: "kani".into(),
            args: Vec::new(),
        }
    }
}

impl KaniConfig {
    pub fn new(executable: impl Into<String>) -> Self {
        Self {
            executable: executable.into(),
            args: Vec::new(),
        }
    }

    pub fn with_arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }
}

/// What an exported artifact binds an [`InvocationPlan`] to. Only the artifact
/// writers construct one, from the bytes they wrote and the bundle they wrote
/// them for; callers cannot create or alter one.
///
/// ```compile_fail
/// use karpal_verify::{CommandKind, PlanBinding};
/// let _ = PlanBinding {
///     backend: CommandKind::Smt,
///     position: None,
///     statement_digests: Vec::new(),
///     input_digests: Vec::new(),
/// };
/// ```
///
/// The crate-private constructors are not callable either:
///
/// ```compile_fail
/// use karpal_verify::{CommandKind, PlanBinding};
/// let _ = PlanBinding::for_statement(
///     CommandKind::Smt,
///     0,
///     String::new(),
///     Vec::new(),
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanBinding {
    backend: CommandKind,
    position: Option<usize>,
    statement_digests: Vec<String>,
    input_digests: Vec<String>,
    driver: Option<LeanDriver>,
    selector: Option<String>,
    module: Option<String>,
}

impl PlanBinding {
    pub fn backend(&self) -> CommandKind {
        self.backend
    }

    pub fn position(&self) -> Option<usize> {
        self.position
    }

    pub fn statement_digests(&self) -> &[String] {
        &self.statement_digests
    }

    pub fn input_digests(&self) -> &[String] {
        &self.input_digests
    }

    pub fn driver(&self) -> Option<LeanDriver> {
        self.driver
    }

    pub fn selector(&self) -> Option<&str> {
        self.selector.as_deref()
    }

    pub fn module(&self) -> Option<&str> {
        self.module.as_deref()
    }

    pub(crate) fn for_statement(
        backend: CommandKind,
        position: usize,
        statement_digest: String,
        input_digests: Vec<String>,
    ) -> Self {
        Self {
            backend,
            position: Some(position),
            statement_digests: vec![statement_digest],
            input_digests,
            driver: None,
            selector: None,
            module: None,
        }
    }

    pub(crate) fn for_module(input_digests: Vec<String>, theorem_digests: Vec<String>) -> Self {
        Self {
            backend: CommandKind::Lean,
            position: None,
            statement_digests: theorem_digests,
            input_digests,
            driver: None,
            selector: None,
            module: None,
        }
    }

    pub(crate) fn for_statement_with_roles(
        backend: CommandKind,
        position: usize,
        statement_digest: String,
        input_digests: Vec<String>,
        driver: Option<LeanDriver>,
        selector: Option<String>,
    ) -> Self {
        let mut binding = Self::for_statement(backend, position, statement_digest, input_digests);
        binding.driver = driver;
        binding.selector = selector;
        binding
    }

    pub(crate) fn for_module_with_driver(
        input_digests: Vec<String>,
        theorem_digests: Vec<String>,
        driver: LeanDriver,
    ) -> Self {
        let mut binding = Self::for_module(input_digests, theorem_digests);
        binding.driver = Some(driver);
        binding
    }

    pub(crate) fn for_module_with_identity(
        input_digests: Vec<String>,
        theorem_digests: Vec<String>,
        driver: LeanDriver,
        module: String,
    ) -> Self {
        let mut binding = Self::for_module_with_driver(input_digests, theorem_digests, driver);
        binding.module = Some(module);
        binding
    }
}

/// Dry-run invocation plan for an external tool.
///
/// The configured executable is trusted to implement the admitted CLI
/// semantics; the argument grammar proves roles and paths, not that an
/// arbitrary executable actually reads or checks the staged input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvocationPlan {
    pub kind: CommandKind,
    pub executable: String,
    pub args: Vec<String>,
    pub working_directory: Option<String>,
    pub input_files: Vec<String>,
    pub obligation_id: Option<usize>,
    /// Set only by the artifact writers; `None` means unbound: the plan runs
    /// as a bare command and certifies nothing.
    pub binding: Option<PlanBinding>,
}

impl InvocationPlan {
    pub fn with_obligation_id(mut self, obligation_id: usize) -> Self {
        self.obligation_id = Some(obligation_id);
        self
    }

    pub(crate) fn bound(mut self, binding: PlanBinding) -> Self {
        self.binding = Some(binding);
        self
    }

    pub fn render_shell(&self) -> String {
        let joined = self
            .args
            .iter()
            .map(|arg| shell_escape(arg))
            .collect::<Vec<_>>()
            .join(" ");
        if joined.is_empty() {
            self.executable.clone()
        } else {
            format!("{} {}", self.executable, joined)
        }
    }
}

#[cfg(feature = "std")]
impl InvocationPlan {
    pub fn smt(config: &SmtConfig, script: impl AsRef<Path>) -> Result<Self, InvocationError> {
        let script = script.as_ref().to_path_buf();
        let working_directory = working_directory_for(&script)?;
        let script_arg =
            path_arg_for_working_directory(&script, working_directory.as_deref(), "script")?;
        let script_string = path_to_string(&script, "script")?;
        validate_executable_string(&config.executable, "SMT")?;
        let admitted_args =
            config.args.is_empty() || (config.args.len() == 1 && config.args[0] == "-smt2");
        if !admitted_args {
            return Err(InvocationError::UnsupportedArguments {
                reason: "SMT accepts only the optional -smt2 flag before the checked input".into(),
            });
        }
        let mut args = config.args.clone();
        args.push(script_arg);
        Ok(Self {
            kind: CommandKind::Smt,
            executable: config.executable.clone(),
            args,
            working_directory,
            input_files: vec![script_string],
            obligation_id: None,
            binding: None,
        })
    }

    pub fn lean(config: &LeanConfig, module: impl AsRef<Path>) -> Result<Self, InvocationError> {
        let module = module.as_ref().to_path_buf();
        match config.driver {
            LeanDriver::Direct => {
                let working_directory = working_directory_for(&module)?;
                let module_arg = path_arg_for_working_directory(
                    &module,
                    working_directory.as_deref(),
                    "module",
                )?;
                let module_string = path_to_string(&module, "module")?;
                validate_executable_string(&config.executable, "Lean")?;
                if !config.args.is_empty() {
                    return Err(InvocationError::UnsupportedArguments {
                        reason: "Lean Direct accepts no arguments".into(),
                    });
                }
                let mut args = config.args.clone();
                args.push(module_arg);
                Ok(Self {
                    kind: CommandKind::Lean,
                    executable: config.executable.clone(),
                    args,
                    working_directory,
                    input_files: vec![module_string],
                    obligation_id: None,
                    binding: None,
                })
            }
            LeanDriver::LakeEnv => {
                let lean_dir = module.parent().unwrap_or_else(|| Path::new("."));
                let root = lean_dir.parent().unwrap_or(lean_dir);
                build_lake_env_plan(config, &module, root)
            }
            LeanDriver::LakeBuild => Err(InvocationError::UnsupportedDriver {
                driver: "LakeBuild",
                reason: "the runner cannot bind a project build to one module; use LakeEnv or Direct",
            }),
        }
    }

    pub fn lean_in_project(
        config: &LeanConfig,
        module: impl AsRef<Path>,
        project_root: impl AsRef<Path>,
    ) -> Result<Self, InvocationError> {
        let module = module.as_ref();
        match config.driver {
            LeanDriver::Direct => Self::lean(config, module),
            LeanDriver::LakeBuild => Err(InvocationError::UnsupportedDriver {
                driver: "LakeBuild",
                reason: "the runner cannot bind a project build to one module; use LakeEnv or Direct",
            }),
            LeanDriver::LakeEnv => build_lake_env_plan(config, module, project_root.as_ref()),
        }
    }

    pub fn kani(
        config: &KaniConfig,
        harness: impl AsRef<Path>,
        harness_name: &str,
    ) -> Result<Self, InvocationError> {
        let harness = harness.as_ref().to_path_buf();
        let working_directory = working_directory_for(&harness)?;
        let harness_arg =
            path_arg_for_working_directory(&harness, working_directory.as_deref(), "harness")?;
        let harness_string = path_to_string(&harness, "harness")?;
        validate_executable_string(&config.executable, "Kani")?;
        if !config.args.is_empty() {
            return Err(InvocationError::UnsupportedArguments {
                reason: "Kani accepts only --harness <selector> <checked input>".into(),
            });
        }
        validate_kani_selector(harness_name)
            .map_err(|reason| InvocationError::UnsupportedArguments { reason })?;
        let mut args = config.args.clone();
        args.push("--harness".into());
        args.push(harness_name.into());
        args.push(harness_arg);
        Ok(Self {
            kind: CommandKind::Kani,
            executable: config.executable.clone(),
            args,
            working_directory,
            input_files: vec![harness_string],
            obligation_id: None,
            binding: None,
        })
    }
}

#[cfg(feature = "std")]
fn build_lake_env_plan(
    config: &LeanConfig,
    module: &Path,
    project_root: &Path,
) -> Result<InvocationPlan, InvocationError> {
    let module_string = path_to_string(module, "module")?;
    let working_directory = path_to_string(project_root, "working directory")?;
    let lakefile = project_root.join("lakefile.lean");
    let toolchain = project_root.join("lean-toolchain");
    let lakefile_string = path_to_string(&lakefile, "module")?;
    let toolchain_string = path_to_string(&toolchain, "module")?;
    validate_executable_string(&config.lake_executable, "Lake")?;
    validate_executable_string(&config.executable, "Lean")?;
    if !config.args.is_empty() || !config.lake_args.is_empty() {
        return Err(InvocationError::UnsupportedArguments {
            reason: "LakeEnv accepts only env <lean_executable> <relative_module>".into(),
        });
    }
    if project_root.as_os_str().is_empty() {
        return Err(InvocationError::UnsupportedArguments {
            reason: "project root is empty".into(),
        });
    }
    if path_has_raw_component(project_root, ".") {
        return Err(InvocationError::UnsupportedArguments {
            reason: "project root contains a . component".into(),
        });
    }
    if path_has_raw_component(project_root, "..") {
        return Err(InvocationError::UnsupportedArguments {
            reason: "project root contains a .. component".into(),
        });
    }
    if path_has_raw_component(module, ".") {
        return Err(InvocationError::UnsupportedArguments {
            reason: "module path contains a . component".into(),
        });
    }
    if path_has_raw_component(module, "..") {
        return Err(InvocationError::UnsupportedArguments {
            reason: "module path contains a .. component".into(),
        });
    }
    let relative =
        module
            .strip_prefix(project_root)
            .map_err(|_| InvocationError::UnsupportedArguments {
                reason: "module is not contained under the project root".into(),
            })?;
    validate_relative_lean_module(relative)?;
    let relative_module = path_to_string(relative, "module")?;
    Ok(InvocationPlan {
        kind: CommandKind::Lean,
        executable: config.lake_executable.clone(),
        args: vec!["env".into(), config.executable.clone(), relative_module],
        working_directory: Some(working_directory),
        input_files: vec![module_string, lakefile_string, toolchain_string],
        obligation_id: None,
        binding: None,
    })
}

#[cfg(feature = "std")]
pub(crate) fn path_has_raw_component(path: &Path, wanted: &str) -> bool {
    path.to_str()
        .is_some_and(|text| text.split(['/', '\\']).any(|segment| segment == wanted))
}

#[cfg(feature = "std")]
pub(crate) fn validate_executable_string(value: &str, role: &str) -> Result<(), InvocationError> {
    if value.is_empty() {
        return Err(InvocationError::UnsupportedArguments {
            reason: format!("{role} executable is empty"),
        });
    }
    if value.starts_with('-') {
        return Err(InvocationError::UnsupportedArguments {
            reason: format!("{role} executable is option-shaped"),
        });
    }
    if value.chars().any(char::is_control) {
        return Err(InvocationError::UnsupportedArguments {
            reason: format!("{role} executable contains control characters"),
        });
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Ok(());
    }
    if value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.contains(std::path::MAIN_SEPARATOR)
    {
        return Err(InvocationError::UnsupportedArguments {
            reason: format!("{role} executable must be absolute or a bare PATH name"),
        });
    }
    Ok(())
}

#[cfg(feature = "std")]
pub(crate) fn validate_kani_selector(selector: &str) -> Result<(), String> {
    if selector.is_empty() {
        return Err("kani selector is empty".into());
    }
    if selector.starts_with('-') {
        return Err("kani selector is option-shaped".into());
    }
    if selector
        .chars()
        .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("kani selector contains whitespace or control characters".into());
    }
    if selector.contains('/')
        || selector.contains('\\')
        || selector.contains(std::path::MAIN_SEPARATOR)
    {
        return Err("kani selector contains a path separator".into());
    }
    Ok(())
}

#[cfg(feature = "std")]
pub(crate) fn validate_relative_lean_module(relative: &Path) -> Result<(), InvocationError> {
    let text = relative
        .to_str()
        .ok_or_else(|| InvocationError::UnsupportedArguments {
            reason: "relative module is not valid UTF-8".into(),
        })?;
    if text.is_empty() {
        return Err(InvocationError::UnsupportedArguments {
            reason: "relative module is empty".into(),
        });
    }
    if path_has_raw_component(relative, ".") {
        return Err(InvocationError::UnsupportedArguments {
            reason: "relative module contains a . component".into(),
        });
    }
    if path_has_raw_component(relative, "..") {
        return Err(InvocationError::UnsupportedArguments {
            reason: "relative module contains a .. component".into(),
        });
    }
    if text.starts_with('-') {
        return Err(InvocationError::UnsupportedArguments {
            reason: "relative module is option-shaped".into(),
        });
    }
    if !text.ends_with(".lean") || text.len() <= ".lean".len() {
        return Err(InvocationError::UnsupportedArguments {
            reason: "relative module must end in .lean".into(),
        });
    }
    if text.chars().any(char::is_control) {
        return Err(InvocationError::UnsupportedArguments {
            reason: "relative module contains control characters".into(),
        });
    }
    let mut names = Vec::new();
    for component in relative.components() {
        match component {
            std::path::Component::Normal(name) => {
                let name = name
                    .to_str()
                    .ok_or_else(|| InvocationError::UnsupportedArguments {
                        reason: "relative module component is not valid UTF-8".into(),
                    })?;
                if name.is_empty() {
                    return Err(InvocationError::UnsupportedArguments {
                        reason: "relative module has an empty component".into(),
                    });
                }
                names.push(name.to_string());
            }
            std::path::Component::CurDir => {
                return Err(InvocationError::UnsupportedArguments {
                    reason: "relative module contains a . component".into(),
                });
            }
            std::path::Component::ParentDir => {
                return Err(InvocationError::UnsupportedArguments {
                    reason: "relative module contains a .. component".into(),
                });
            }
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                return Err(InvocationError::UnsupportedArguments {
                    reason: "relative module must be relative".into(),
                });
            }
        }
    }
    if names.is_empty() {
        return Err(InvocationError::UnsupportedArguments {
            reason: "relative module is empty".into(),
        });
    }
    let last = names.len() - 1;
    for name in &names[..last] {
        if name == "lakefile.lean" || name == "lean-toolchain" {
            return Err(InvocationError::UnsupportedArguments {
                reason: "relative module uses a reserved project path component".into(),
            });
        }
    }
    if names.len() == 1 && (names[0] == "lakefile.lean" || names[0] == "lean-toolchain") {
        return Err(InvocationError::UnsupportedArguments {
            reason: "relative module collides with a reserved project file".into(),
        });
    }
    Ok(())
}
#[cfg(feature = "std")]
fn working_directory_for(path: &Path) -> Result<Option<String>, InvocationError> {
    match path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        Some(parent) => Ok(Some(path_to_string(parent, "working directory")?)),
        None => Ok(None),
    }
}

#[cfg(feature = "std")]
fn path_arg_for_working_directory(
    path: &Path,
    working_directory: Option<&str>,
    role: &'static str,
) -> Result<String, InvocationError> {
    if working_directory.is_some() {
        match path.file_name().and_then(|file_name| file_name.to_str()) {
            Some(file_name) => Ok(String::from(file_name)),
            None => path_to_string(path, role),
        }
    } else {
        path_to_string(path, role)
    }
}

#[cfg(feature = "std")]
fn path_to_string(path: &Path, role: &'static str) -> Result<String, InvocationError> {
    path.to_str()
        .map(String::from)
        .ok_or_else(|| InvocationError::NonUtf8Path {
            role,
            path: path.to_path_buf(),
        })
}

fn shell_escape(arg: &str) -> String {
    if arg
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.' | ':'))
    {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_render_quotes_complex_args() {
        let plan = InvocationPlan {
            kind: CommandKind::Lean,
            executable: "lean".into(),
            args: vec!["My File.lean".into()],
            working_directory: None,
            input_files: vec!["My File.lean".into()],
            obligation_id: None,
            binding: None,
        };
        assert!(plan.render_shell().contains("'My File.lean'"));
    }

    #[cfg(feature = "std")]
    #[test]
    fn smt_plan_includes_script_path() {
        let plan = InvocationPlan::smt(
            &SmtConfig::default(),
            std::path::PathBuf::from("out/test.smt2"),
        )
        .expect("UTF-8 path should build");
        assert_eq!(plan.kind, CommandKind::Smt);
        assert!(plan.input_files[0].ends_with("test.smt2"));
    }

    #[cfg(feature = "std")]
    #[test]
    fn lean_project_plan_uses_lake_from_project_root() {
        let plan = InvocationPlan::lean(
            &LeanConfig::default().with_driver(LeanDriver::LakeEnv),
            std::path::PathBuf::from("target/verify/lean/KarpalVerify.lean"),
        )
        .expect("UTF-8 path should build");
        assert_eq!(plan.kind, CommandKind::Lean);
        assert_eq!(plan.executable, "lake");
        assert_eq!(plan.working_directory.as_deref(), Some("target/verify"));
        assert_eq!(plan.args, vec!["env", "lean", "lean/KarpalVerify.lean"]);
        assert!(
            plan.input_files
                .iter()
                .any(|path| path.ends_with("lakefile.lean"))
        );
        assert!(
            plan.input_files
                .iter()
                .any(|path| path.ends_with("lean-toolchain"))
        );
    }

    #[cfg(feature = "std")]
    #[test]
    fn lean_project_plan_can_use_lake_build() {
        let error = InvocationPlan::lean(
            &LeanConfig::default().with_driver(LeanDriver::LakeBuild),
            std::path::PathBuf::from("target/verify/lean/KarpalVerify.lean"),
        )
        .expect_err("LakeBuild must be refused at construction");
        assert!(matches!(
            error,
            InvocationError::UnsupportedDriver {
                driver: "LakeBuild",
                ..
            }
        ));
    }

    #[cfg(feature = "std")]
    #[test]
    fn kani_plan_invokes_standalone_kani_for_generated_harness() {
        let plan = InvocationPlan::kani(
            &KaniConfig::default(),
            std::path::PathBuf::from("target/verify/kani/sum_assoc.rs"),
            "sum_assoc",
        )
        .expect("UTF-8 path should build");
        assert_eq!(plan.kind, CommandKind::Kani);
        assert_eq!(plan.executable, "kani");
        assert_eq!(plan.args, vec!["--harness", "sum_assoc", "sum_assoc.rs"]);
        assert_eq!(
            plan.working_directory.as_deref(),
            Some("target/verify/kani")
        );
        assert!(plan.input_files[0].ends_with("sum_assoc.rs"));
    }
}
