// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! U41 typed statement language and shell renderer core.
//!
//! Caller data reaches shell text only through `shell_quote` as a whole word.
//! Validated path/pattern representations are private: construction checks
//! run once and every caller-supplied literal fragment is independently
//! quoted in concatenation with fixed expansions.

use std::path::{Component, Path, PathBuf};

use super::{FIXTURE_FAILURE_EXIT, FixtureKind, shell_quote};

/// D7: stated upper bound (inclusive) for a PID witness.
pub const FX_PID_MAX: u64 = 2_147_483_647;

/// D1: a declared shell variable name. User variables live in a private
/// namespace (`_fx_v_<name>`) that neither the prologue nor generated state
/// uses, and prologue/generated prefixes are refused outright.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Variable(String);

impl Variable {
    pub fn new(name: &str) -> Result<Self, String> {
        let bytes = name.as_bytes();
        let valid = !bytes.is_empty()
            && (bytes[0] == b'_' || bytes[0].is_ascii_alphabetic())
            && bytes
                .iter()
                .all(|b| *b == b'_' || b.is_ascii_alphanumeric());
        if !valid {
            return Err(format!("invalid variable name: '{name}'"));
        }
        const RESERVED: &[&str] = &[
            "IFS",
            "PATH",
            "TMPDIR",
            "HOME",
            "PWD",
            "OLDPWD",
            "ENV",
            "BASH_ENV",
            "SHELLOPTS",
            "PS4",
        ];
        let lowered = name.to_ascii_lowercase();
        if name.starts_with("FX_")
            || name.starts_with("fx_")
            || name.starts_with("_fx_")
            || name.starts_with("_u41_")
            || name.starts_with("U41_")
            || name.starts_with("u41_")
            || name.starts_with("_u41")
            || RESERVED.contains(&name)
            || lowered.starts_with("u41_")
        {
            return Err(format!("reserved variable name: '{name}'"));
        }
        Ok(Self(name.to_string()))
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    /// The shell identifier used for this declared fixture variable.
    pub fn shell_name(&self) -> String {
        format!("_fx_v_{}", self.0)
    }
}

pub fn var(name: &str) -> Variable {
    Variable::new(name).unwrap_or_else(|error| panic!("{error}"))
}

/// A typed shell value word. `Arg` is a historical alias.
#[derive(Clone, Debug)]
pub enum Value {
    Lit(String),
    Var(Variable),
    Pos(usize),
    Pid,
    Evidence,
    Pwd,
}

pub type Arg = Value;

impl Value {
    pub fn lit(value: impl Into<String>) -> Self {
        Self::Lit(value.into())
    }

    pub fn path(path: &Path) -> Self {
        Self::Lit(
            path.to_str()
                .unwrap_or_else(|| panic!("path argument must be UTF-8: {}", path.display()))
                .to_string(),
        )
    }

    pub fn var(var: &Variable) -> Self {
        Self::Var(var.clone())
    }

    pub fn pos(index: usize) -> Self {
        Self::Pos(index)
    }

    pub(super) fn render_word(&self) -> Result<String, String> {
        match self {
            Self::Lit(value) => {
                if value.contains('\0') {
                    return Err("value contains NUL".into());
                }
                Ok(shell_quote(value))
            }
            Self::Var(var) => Ok(format!("\"${{{}}}\"", var.shell_name())),
            Self::Pos(index) => {
                if *index == 0 {
                    return Err("positional index starts at 1".into());
                }
                Ok(format!("\"${{{index}-}}\""))
            }
            Self::Pid => Ok("\"$$\"".into()),
            Self::Evidence => Ok("\"${FX_EVIDENCE_DIR}\"".into()),
            Self::Pwd => Ok("\"${PWD}\"".into()),
        }
    }

    pub(super) fn render(&self) -> Result<String, String> {
        self.render_word()
    }

    fn is_dynamic(&self) -> bool {
        matches!(
            self,
            Self::Var(_) | Self::Pos(_) | Self::Pwd | Self::Evidence
        )
    }
}

/// A closed device path explicitly allowed as a command operand (D17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    DevZero,
    DevNull,
}

impl Device {
    pub(super) fn path(self) -> &'static str {
        match self {
            Self::DevZero => "/dev/zero",
            Self::DevNull => "/dev/null",
        }
    }
}

/// A command operand. Path operands are typed so a relative literal cannot be
/// passed as a path without construction validation.
#[derive(Clone, Debug)]
pub enum CommandArg {
    /// Non-path data word (options, counts, patterns, pids).
    Data(Value),
    /// Static path: construction-validated absolute under the owned root.
    Path(PathBuf),
    /// Dynamic runtime path: checked absolute, traversal-free and symlink-free
    /// under the owned root before the command runs.
    RuntimePath(Value),
    /// Closed special device.
    Device(Device),
}

impl CommandArg {
    fn is_path(&self) -> bool {
        matches!(self, Self::Path(_) | Self::RuntimePath(_) | Self::Device(_))
    }
}

/// A typed signal for the closed `kill` command. General suspension signals
/// (STOP/CONT) do not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Zero,
    Hup,
    Int,
    Quit,
    Term,
    Kill,
    Usr1,
    Usr2,
}

impl Signal {
    fn flag(self) -> &'static str {
        match self {
            Self::Zero => "-0",
            Self::Hup => "-HUP",
            Self::Int => "-INT",
            Self::Quit => "-QUIT",
            Self::Term => "-TERM",
            Self::Kill => "-KILL",
            Self::Usr1 => "-USR1",
            Self::Usr2 => "-USR2",
        }
    }
}

/// D1/D16: closed enum of sanctioned external commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandName {
    Cat,
    Ls,
    Wc,
    Head,
    Tr,
    Grep,
    Cmp,
    Touch,
    Mkdir,
    Cp,
    Basename,
    Sleep,
    Kill(Signal),
}

impl CommandName {
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Cat => "cat",
            Self::Ls => "ls",
            Self::Wc => "wc",
            Self::Head => "head",
            Self::Tr => "tr",
            Self::Grep => "grep",
            Self::Cmp => "cmp",
            Self::Touch => "touch",
            Self::Mkdir => "mkdir",
            Self::Cp => "cp",
            Self::Basename => "basename",
            Self::Sleep => "sleep",
            Self::Kill(_) => "kill",
        }
    }
}

/// Typed redirections: stdin from a file, stdout or stderr to a file.
#[derive(Clone, Debug, Default)]
pub struct Redirections {
    pub stdin: Option<PathBuf>,
    pub stdout: Option<PathBuf>,
    pub stderr: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct CommandInvocation {
    pub name: CommandName,
    pub args: Vec<CommandArg>,
    pub redir: Redirections,
}

impl CommandInvocation {
    pub fn new(name: CommandName) -> Self {
        Self {
            name,
            args: Vec::new(),
            redir: Redirections::default(),
        }
    }

    pub fn arg(mut self, arg: Value) -> Self {
        self.args.push(CommandArg::Data(arg));
        self
    }

    pub fn data(mut self, arg: Value) -> Self {
        self.args.push(CommandArg::Data(arg));
        self
    }

    pub fn lit(mut self, value: impl Into<String>) -> Self {
        self.args.push(CommandArg::Data(Value::Lit(value.into())));
        self
    }

    pub fn pos(mut self, index: usize) -> Self {
        self.args.push(CommandArg::Data(Value::Pos(index)));
        self
    }

    pub fn path(mut self, path: &Path) -> Self {
        self.args.push(CommandArg::Path(path.to_path_buf()));
        self
    }

    pub fn runtime_path(mut self, value: Value) -> Self {
        self.args.push(CommandArg::RuntimePath(value));
        self
    }

    pub fn device(mut self, device: Device) -> Self {
        self.args.push(CommandArg::Device(device));
        self
    }

    pub fn stdin(mut self, path: &Path) -> Self {
        self.redir.stdin = Some(path.to_path_buf());
        self
    }

    pub fn stdout(mut self, path: &Path) -> Self {
        self.redir.stdout = Some(path.to_path_buf());
        self
    }

    pub fn stderr(mut self, path: &Path) -> Self {
        self.redir.stderr = Some(path.to_path_buf());
        self
    }
}

/// D1/D15/D16/D17 typed fixture statements.
#[derive(Clone, Debug)]
pub enum Statement {
    Run(CommandInvocation),
    AssignFromCommand {
        var: Variable,
        command: CommandInvocation,
    },
    Emit {
        value: Value,
        newline: bool,
        stderr: bool,
    },
    WriteFile {
        path: PathBuf,
        content: String,
    },
    /// Fixed control operation: write to the portable full device.
    FullDeviceWrite {
        content: String,
    },
    /// Checked write of a runtime value (for example a child PID).
    WriteRuntimeValue {
        path: PathBuf,
        value: Value,
        newline: bool,
    },
    AppendLine {
        path: PathBuf,
        line: String,
    },
    /// Write positional arguments (one per line) and then working directory.
    RecordArgvAndCwd {
        path: PathBuf,
    },
    /// Touch a runtime absolute path under the owned root.
    TouchRuntimePath {
        path: Value,
    },
    If {
        predicate: Predicate,
        then_body: Vec<Statement>,
        else_body: Vec<Statement>,
    },
    BoundedLoop {
        condition: Predicate,
        limit: u32,
        body: Vec<Statement>,
    },
    EndlessLoop {
        body: Vec<Statement>,
    },
    ForEachLine {
        path: PathBuf,
        line_var: Variable,
        expected_lines: Option<u64>,
        body: Vec<Statement>,
    },
    RequireDelimiter {
        path: PathBuf,
        delimiter: String,
        terminal: bool,
    },
    Assert {
        predicate: Predicate,
        message: String,
    },
    Attempt {
        label: String,
    },
    Marker {
        path: PathBuf,
        label: String,
    },
    Sleep {
        millis: u64,
    },
    Exit {
        code: u8,
    },
    ReadPidFile {
        var: Variable,
        path: PathBuf,
    },
    /// D15: a supervised descendant that holds inherited pipes after the main
    /// script exits.
    PipeHoldingDescendant {
        hold_ms: u64,
    },
    /// D15: PID-preserving sentinel launcher (verified target only).
    SentinelLauncher(SentinelLauncher),
}

/// Closed typed target for the PID-preserving launcher.
#[derive(Clone, Debug)]
pub enum SentinelTarget {
    /// Execute the running test binary with exactly `--exact <test>`.
    CurrentTestBinary { exact_test: String, nocapture: bool },
    /// Execute a fixture script the harness created and registered.
    VerifiedFixture(PathBuf),
}

/// Narrow D15 sentinel-launcher parameters. Validated representations are
/// private; the prefix is an owned-root relative literal (independently
/// quoted when rendered).
#[derive(Clone, Debug)]
pub struct SentinelLauncher {
    sentinel_prefix: String,
    marker_name: String,
    marker_content: String,
    record_name: String,
    target: SentinelTarget,
    pid_record: Option<PathBuf>,
}

impl SentinelLauncher {
    pub fn new(sentinel_prefix: impl Into<String>, target: SentinelTarget) -> Result<Self, String> {
        let sentinel_prefix = sentinel_prefix.into();
        validate_sentinel_prefix(&sentinel_prefix)?;
        Ok(Self {
            sentinel_prefix,
            marker_name: "not-owned".into(),
            marker_content: "keep\n".into(),
            record_name: "sentinel-path".into(),
            target,
            pid_record: None,
        })
    }

    pub fn with_marker(
        mut self,
        name: impl Into<String>,
        content: impl Into<String>,
    ) -> Result<Self, String> {
        let name = name.into();
        let content = content.into();
        validate_plain_filename(&name, "sentinel marker name")?;
        if content.contains('\0') {
            return Err("sentinel marker content must not contain NUL".into());
        }
        self.marker_name = name;
        self.marker_content = content;
        Ok(self)
    }

    pub fn with_record_name(mut self, name: impl Into<String>) -> Result<Self, String> {
        let name = name.into();
        validate_plain_filename(&name, "sentinel record name")?;
        self.record_name = name;
        Ok(self)
    }

    pub fn with_pid_record(mut self, path: PathBuf) -> Self {
        self.pid_record = Some(path);
        self
    }

    pub(super) fn prefix(&self) -> &str {
        &self.sentinel_prefix
    }

    pub(super) fn marker_name(&self) -> &str {
        &self.marker_name
    }

    pub(super) fn marker_content(&self) -> &str {
        &self.marker_content
    }

    pub(super) fn record_name(&self) -> &str {
        &self.record_name
    }

    pub(super) fn target(&self) -> &SentinelTarget {
        &self.target
    }

    pub(super) fn pid_record(&self) -> Option<&PathBuf> {
        self.pid_record.as_ref()
    }
}

pub(super) fn validate_sentinel_prefix(prefix: &str) -> Result<(), String> {
    if prefix.is_empty()
        || prefix.contains('\0')
        || prefix.contains('\n')
        || prefix.contains('\r')
        || prefix.contains('/')
    {
        return Err("sentinel prefix must be one non-empty slash-free component".into());
    }
    Ok(())
}

pub(super) fn validate_plain_filename(name: &str, what: &str) -> Result<(), String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('\0')
        || name.contains('/')
        || name.contains('\n')
        || name.contains('\r')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
    {
        return Err(format!("{what} must be a plain name"));
    }
    Ok(())
}

/// Typed predicate. An error in a predicate fails the fixture; it is never
/// collapsed into `false`.
#[derive(Clone, Debug)]
pub enum Predicate {
    FileExists(PathBuf),
    RegularFile(PathBuf),
    NonEmpty(PathBuf),
    FileByteCount {
        path: PathBuf,
        count: u64,
    },
    Equal(Value, Value),
    ArgEquals {
        index: usize,
        value: String,
    },
    ArgCount(usize),
    PatternMatchesFile {
        pattern: String,
        path: PathBuf,
    },
    VariableNonEmpty(Variable),
    PidLive(Value),
    FilesDiffer {
        before: PathBuf,
        after: PathBuf,
    },
    /// A plain-named entry directly under the owned root (bound to the owned
    /// root, never to the ambient working directory).
    WorkingDirectoryEntry {
        name: String,
    },
    Not(Box<Predicate>),
}

/// Fault plan kinds (D14 test-only). Read from the single environment
/// variable the acceptance driver sets; tests never mutate the environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    OutputThenFailure,
    FailureBeforeOutput,
    FailureWithIntendedStatus,
    FailingBuiltinWrite,
    FailingRead,
    FirstInvocationOnly,
}

impl FaultKind {
    pub(super) fn parse(text: &str) -> Option<Self> {
        match text {
            "output_then_failure" => Some(Self::OutputThenFailure),
            "failure_before_output" => Some(Self::FailureBeforeOutput),
            "failure_with_intended_status" => Some(Self::FailureWithIntendedStatus),
            "failing_builtin_write" => Some(Self::FailingBuiltinWrite),
            "failing_read" => Some(Self::FailingRead),
            "first_invocation_only" => Some(Self::FirstInvocationOnly),
            _ => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::OutputThenFailure => "output_then_failure",
            Self::FailureBeforeOutput => "failure_before_output",
            Self::FailureWithIntendedStatus => "failure_with_intended_status",
            Self::FailingBuiltinWrite => "failing_builtin_write",
            Self::FailingRead => "failing_read",
            Self::FirstInvocationOnly => "first_invocation_only",
        }
    }
}

/// The accepted fault plan modes from `KARPAL_U41_FAULT`.
#[derive(Clone, Debug)]
pub(super) enum FaultPlan {
    Enumerate {
        log: PathBuf,
    },
    Fault {
        site: String,
        fault: FaultKind,
        log: Option<PathBuf>,
    },
}

impl FaultPlan {
    pub(super) fn from_env() -> Option<Self> {
        let raw = std::env::var("KARPAL_U41_FAULT").ok()?;
        let mut mode = None;
        let mut log = None;
        let mut site = None;
        let mut fault = None;
        for field in raw.split(';') {
            if let Some((key, value)) = field.split_once('=') {
                match key {
                    "mode" => mode = Some(value.to_string()),
                    "log" => log = Some(PathBuf::from(value)),
                    "site" => site = Some(value.to_string()),
                    "fault" => fault = Some(value.to_string()),
                    _ => {}
                }
            }
        }
        match mode.as_deref() {
            Some("enumerate") => log.map(|log| Self::Enumerate { log }),
            Some("fault") => {
                let site = site?;
                let fault = FaultKind::parse(&fault?)?;
                Some(Self::Fault { site, fault, log })
            }
            _ => None,
        }
    }
}

pub struct Renderer<'a> {
    pub identity: &'a str,
    pub owned_root: PathBuf,
    pub kind: FixtureKind,
    pub defs: Vec<String>,
    path_seq: std::cell::Cell<usize>,
    planned_faults: Vec<(String, FaultKind)>,
    fault_log: Option<PathBuf>,
    enumerate_log: Option<PathBuf>,
    intended_exit: u32,
}

impl<'a> Renderer<'a> {
    pub fn new(identity: &'a str, owned_root: &Path, kind: FixtureKind) -> Self {
        let mut planned_faults = Vec::new();
        let mut fault_log = None;
        let mut enumerate_log = None;
        if let Some(plan) = FaultPlan::from_env() {
            match plan {
                FaultPlan::Enumerate { log } => enumerate_log = Some(log),
                FaultPlan::Fault { site, fault, log } => {
                    planned_faults.push((site, fault));
                    fault_log = log;
                }
            }
        }
        Self {
            identity,
            owned_root: owned_root.to_path_buf(),
            kind,
            defs: Vec::new(),
            path_seq: std::cell::Cell::new(0),
            planned_faults,
            fault_log,
            enumerate_log,
            intended_exit: 0,
        }
    }

    pub(super) fn set_intended_exit(&mut self, statements: &[Statement]) {
        self.intended_exit = declared_exit(statements).unwrap_or(0);
    }

    pub(super) fn intended_exit(&self) -> u32 {
        self.intended_exit
    }

    pub(super) fn site_identifier(&self, path: &str) -> String {
        format!("{}#{}", self.identity, path)
    }

    pub(super) fn tag(&self, site_path: &str, kind: &str) -> String {
        format!(
            "# karpal-u41-site {} {}",
            self.site_identifier(site_path),
            kind
        )
    }

    pub(super) fn line(&self, buf: &mut String, code: &str, site: &str, kind: &str) {
        buf.push_str(&self.tag(site, kind));
        buf.push('\n');
        buf.push_str(code);
        buf.push('\n');
    }

    pub(super) fn record_site(&self, site: &str, kind: &str) -> Result<(), String> {
        if let Some(log) = &self.enumerate_log {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)
                .map_err(|error| format!("open fault log {}: {error}", log.display()))?;
            writeln!(
                file,
                "site\t{}\t{}\t{}\t{}",
                self.identity,
                site,
                kind,
                fixture_kind_name(self.kind)
            )
            .map_err(|error| format!("write fault log {}: {error}", log.display()))?;
        }
        Ok(())
    }

    /// Validate and render a static path: absolute, under the owned root, with
    /// no traversal component and no existing symlink ancestry escaping it.
    pub(super) fn owned_path(&self, path: &Path, what: &str) -> Result<String, String> {
        let text = path
            .to_str()
            .ok_or_else(|| format!("{what} path is not UTF-8: {}", path.display()))?;
        if text.is_empty() {
            return Err(format!("{what} path is empty"));
        }
        if text.contains('\0') {
            return Err(format!("{what} path contains NUL"));
        }
        if text.contains('\n') || text.contains('\r') {
            return Err(format!("{what} path contains a line break"));
        }
        if !path.is_absolute() {
            return Err(format!("path is not absolute: {text}"));
        }
        if path
            .components()
            .any(|component| matches!(component, Component::ParentDir))
        {
            return Err(format!("path contains traversal component: {text}"));
        }
        if !path.starts_with(&self.owned_root) {
            return Err(format!(
                "path is outside owned root {}: {text}",
                self.owned_root.display()
            ));
        }
        // Refuse existing symlink ancestry that resolves outside the owned
        // root (or any symlink component at all, as the conservative rule).
        let root_canonical =
            std::fs::canonicalize(&self.owned_root).unwrap_or_else(|_| self.owned_root.clone());
        let relative = path
            .strip_prefix(&self.owned_root)
            .map_err(|_| format!("path is outside owned root: {text}"))?;
        let mut prefix = self.owned_root.clone();
        for component in relative.components() {
            prefix.push(component.as_os_str());
            if let Ok(metadata) = std::fs::symlink_metadata(&prefix)
                && metadata.file_type().is_symlink()
            {
                let resolved = std::fs::canonicalize(&prefix).unwrap_or_else(|_| prefix.clone());
                if !resolved.starts_with(&root_canonical) {
                    return Err(format!(
                        "path reaches outside owned root through a symlink: {text}"
                    ));
                }
                return Err(format!("path traverses a symlink component: {text}"));
            }
        }
        Ok(text.to_string())
    }

    pub(super) fn owned_root_q(&self) -> String {
        shell_quote(
            self.owned_root
                .to_str()
                .expect("owned root checked UTF-8 in mod.rs"),
        )
    }

    pub(super) fn fx_call(parts: &[String]) -> String {
        let mut words = vec!["fx".to_string()];
        words.extend(parts.iter().cloned());
        words.join(" ")
    }

    pub(super) fn text_part(text: &str) -> String {
        shell_quote(text)
    }

    pub(super) fn runtime_part(name: &str) -> String {
        format!("\"${{{name}}}\"")
    }

    /// Render a dynamic path value with one runtime validation helper call,
    /// returning the shell word for the checked path.
    pub(super) fn render_value_path_check(
        &mut self,
        value: &Value,
        site: &str,
        kind: &str,
        buf: &mut String,
    ) -> Result<String, String> {
        if let Value::Lit(text) = value {
            let path = Path::new(text);
            let validated = self.owned_path(path, "runtime")?;
            return Ok(shell_quote(&validated));
        }
        if !value.is_dynamic() {
            return Err("path value is not a path".into());
        }
        if matches!(value, Value::Pwd | Value::Evidence) {
            return Err("value is not an owned-root path operand".into());
        }
        let rendered = value.render()?;
        let seq = self.path_seq.get();
        self.path_seq.set(seq + 1);
        let tmp = format!("_u41_path_{}_{}", fn_suffix(site), seq);
        self.line(buf, &format!("{tmp}={rendered}"), site, kind);
        self.line(
            buf,
            &format!("u41_check_path \"${{{tmp}}}\""),
            site,
            &format!("{kind}-path-check"),
        );
        Ok(format!("\"${{{tmp}}}\""))
    }

    pub(super) fn render_command_words(
        &mut self,
        command: &CommandInvocation,
        capture_stdout: bool,
        site: &str,
        buf: &mut String,
    ) -> Result<String, String> {
        let mut words = vec![command.name.word().to_string()];
        if let CommandName::Kill(signal) = command.name {
            words.push(signal.flag().to_string());
        }
        let name = command.name;
        match name {
            CommandName::Cat
            | CommandName::Wc
            | CommandName::Touch
            | CommandName::Mkdir
            | CommandName::Cp
            | CommandName::Basename => {
                for arg in &command.args {
                    match arg {
                        CommandArg::Path(path) => {
                            let p = self.owned_path(path, "command")?;
                            words.push(shell_quote(&p));
                        }
                        CommandArg::RuntimePath(value) => {
                            let q =
                                self.render_value_path_check(value, site, "command-path", buf)?;
                            words.push(q);
                        }
                        _ => {
                            return Err(format!(
                                "{} requires path operands only",
                                command.name.word()
                            ));
                        }
                    }
                }
            }
            CommandName::Cmp => {
                for arg in &command.args {
                    match arg {
                        CommandArg::Path(path) => {
                            let p = self.owned_path(path, "command")?;
                            words.push(shell_quote(&p));
                        }
                        CommandArg::RuntimePath(value) => {
                            let q =
                                self.render_value_path_check(value, site, "command-path", buf)?;
                            words.push(q);
                        }
                        CommandArg::Data(Value::Lit(flag)) if flag == "-s" => {
                            words.push(shell_quote(flag));
                        }
                        _ => return Err("cmp accepts path operands or -s".into()),
                    }
                }
            }
            CommandName::Ls => {
                for arg in &command.args {
                    match arg {
                        CommandArg::Path(path) => {
                            let p = self.owned_path(path, "command")?;
                            words.push(shell_quote(&p));
                        }
                        CommandArg::RuntimePath(value) => {
                            let q =
                                self.render_value_path_check(value, site, "command-path", buf)?;
                            words.push(q);
                        }
                        CommandArg::Data(Value::Lit(flag)) if flag.starts_with('-') => {
                            words.push(shell_quote(flag));
                        }
                        _ => return Err("ls accepts typed paths or dash options".into()),
                    }
                }
            }
            CommandName::Head => {
                let mut data_iter = command.args.iter();
                let label = data_iter.next().ok_or("head requires -c")?;
                let count = data_iter.next().ok_or("head requires a byte count")?;
                let target = data_iter.next().ok_or("head requires a source")?;
                if data_iter.next().is_some() {
                    return Err("head accepts at most three operands".into());
                }
                match label {
                    CommandArg::Data(Value::Lit(flag)) if flag == "-c" => {
                        words.push(shell_quote(flag));
                    }
                    _ => return Err("head first operand must be data -c".into()),
                }
                match count {
                    CommandArg::Data(Value::Lit(n))
                        if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) =>
                    {
                        words.push(shell_quote(n));
                    }
                    _ => return Err("head count must be decimal data".into()),
                }
                match target {
                    CommandArg::Device(device) => words.push(shell_quote(device.path())),
                    CommandArg::Path(path) => {
                        let p = self.owned_path(path, "command")?;
                        words.push(shell_quote(&p));
                    }
                    CommandArg::RuntimePath(value) => {
                        let q = self.render_value_path_check(value, site, "command-path", buf)?;
                        words.push(q);
                    }
                    _ => return Err("head source must be a typed path or closed device".into()),
                }
            }
            CommandName::Tr => {
                for arg in &command.args {
                    match arg {
                        CommandArg::Data(value) => words.push(value.render()?),
                        _ => return Err("tr operands are data only".into()),
                    }
                }
            }
            CommandName::Grep => {
                if command.args.is_empty() {
                    return Err("grep requires a pattern".into());
                }
                let last = command.args.len() - 1;
                for (index, arg) in command.args.iter().enumerate() {
                    if index == last {
                        match arg {
                            CommandArg::Path(path) => {
                                let p = self.owned_path(path, "command")?;
                                words.push(shell_quote(&p));
                            }
                            CommandArg::RuntimePath(value) => {
                                let q =
                                    self.render_value_path_check(value, site, "command-path", buf)?;
                                words.push(q);
                            }
                            _ => return Err("grep final operand must be a typed path".into()),
                        }
                    } else {
                        match arg {
                            CommandArg::Data(value) => words.push(value.render()?),
                            _ => return Err("grep leading operands are data only".into()),
                        }
                    }
                }
            }
            CommandName::Sleep => {
                let mut operands = command.args.iter();
                let first = operands.next().ok_or("sleep requires a duration")?;
                if operands.next().is_some() {
                    return Err("sleep accepts one duration".into());
                }
                match first {
                    CommandArg::Data(Value::Lit(text))
                        if !text.is_empty()
                            && text.bytes().all(|b| b.is_ascii_digit() || b == b'.') =>
                    {
                        words.push(shell_quote(text));
                    }
                    _ => return Err("sleep duration must be decimal data".into()),
                }
            }
            CommandName::Kill(_) => {
                if command.args.len() != 1 {
                    return Err("kill requires one pid operand".into());
                }
                match &command.args[0] {
                    CommandArg::Data(value) => words.push(value.render()?),
                    _ => return Err("kill operand must be a pid value".into()),
                }
            }
        }
        if capture_stdout && command.redir.stdout.is_some() {
            return Err("a captured command cannot redirect stdout".into());
        }
        Ok(words.join(" "))
    }

    pub(super) fn render_redirections(
        &mut self,
        command: &CommandInvocation,
    ) -> Result<String, String> {
        let mut out = Vec::new();
        if let Some(path) = &command.redir.stdin {
            let p = self.owned_path(path, "redirection")?;
            out.push(format!("< {}", shell_quote(&p)));
        }
        if let Some(path) = &command.redir.stdout {
            let p = self.owned_path(path, "redirection")?;
            out.push(format!("> {}", shell_quote(&p)));
        }
        if let Some(path) = &command.redir.stderr {
            let p = self.owned_path(path, "redirection")?;
            out.push(format!("2> {}", shell_quote(&p)));
        }
        Ok(out.join(" "))
    }

    pub(super) fn render_statements(
        &mut self,
        statements: &[Statement],
        prefix: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        for (index, statement) in statements.iter().enumerate() {
            let site = format!("{prefix}s{}", index + 1);
            self.render_statement_at(statement, &site, buf)?;
        }
        Ok(())
    }

    fn render_statement_at(
        &mut self,
        statement: &Statement,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let site_id = self.site_identifier(site);
        let fault = self
            .planned_faults
            .iter()
            .find(|(planned, _)| planned == &site_id)
            .map(|(_, fault)| *fault);
        if let Some(fault) = fault {
            return self.render_faulted_statement(statement, site, fault, buf);
        }
        self.render_statement(statement, site, buf)
    }

    fn render_faulted_statement(
        &mut self,
        _statement: &Statement,
        site: &str,
        fault: FaultKind,
        buf: &mut String,
    ) -> Result<(), String> {
        let suffix = fn_suffix(site);
        let delivery_targets = self.delivery_commands(site, fault);
        let site_id = self.site_identifier(site);
        match fault {
            FaultKind::OutputThenFailure => {
                buf.push_str(&delivery_targets);
                self.line(buf, "printf 'fault-output\\n'", site, "fault");
                let call = Self::fx_call(&[
                    Self::text_part("injected fault output-then-failure at "),
                    shell_quote(&site_id),
                ]);
                self.line(buf, &call, site, "fault");
            }
            FaultKind::FailureBeforeOutput => {
                buf.push_str(&delivery_targets);
                let call = Self::fx_call(&[
                    Self::text_part("injected fault failure-before-output at "),
                    shell_quote(&site_id),
                ]);
                self.line(buf, &call, site, "fault");
            }
            FaultKind::FailureWithIntendedStatus => {
                buf.push_str(&delivery_targets);
                let code = self.intended_exit();
                self.line(
                    buf,
                    &format!("FX_DECLARED_EXIT={code}; exit {code}"),
                    site,
                    "fault",
                );
            }
            FaultKind::FailingBuiltinWrite => {
                buf.push_str(&delivery_targets);
                self.line(buf, "printf() { return 1; }", site, "fault");
                self.line(buf, "_u41_fault_st=0", site, "fault");
                self.line(
                    buf,
                    "printf '%s' x > /dev/null || _u41_fault_st=$?",
                    site,
                    "fault",
                );
                self.line(
                    buf,
                    &format!(
                        "if [ \"${{_u41_fault_st}}\" = 0 ]; then {}; else {}; fi",
                        Self::fx_call(&[Self::text_part(
                            "injected failing builtin write unreported"
                        )]),
                        Self::fx_call(&[Self::text_part("injected failing builtin write")])
                    ),
                    site,
                    "fault",
                );
            }
            FaultKind::FailingRead => {
                buf.push_str(&delivery_targets);
                self.line(buf, "read() { return 2; }", site, "fault");
                self.line(buf, "_u41_fault_st=0", site, "fault");
                self.line(
                    buf,
                    "IFS= read -r _u41_fault_line || _u41_fault_st=$?",
                    site,
                    "fault",
                );
                let call = Self::fx_call(&[
                    Self::text_part("injected failing read status "),
                    Self::runtime_part("_u41_fault_st"),
                ]);
                self.line(buf, &call, site, "fault");
            }
            FaultKind::FirstInvocationOnly => {
                let marker = format!("\"$FX_EVIDENCE_DIR/.u41-first-{suffix}\"");
                self.line(
                    buf,
                    &format!("if [ ! -e {marker} ]; then : > {marker} || :"),
                    site,
                    "fault",
                );
                buf.push_str(&delivery_targets);
                let call = Self::fx_call(&[
                    Self::text_part("injected fault first-invocation at "),
                    shell_quote(&site_id),
                ]);
                self.line(buf, &format!("  {call}"), site, "fault");
                self.line(buf, "fi", site, "fault");
            }
        }
        Ok(())
    }

    fn delivery_commands(&self, site: &str, fault: FaultKind) -> String {
        let site_id = self.site_identifier(site);
        let mut lines = String::new();
        let line = format!("fault-delivered {} {}\n", site_id, fault.name());
        lines.push_str(&format!(
            "command printf '%s' {} >> \"$FX_EVIDENCE_DIR/fault-delivered.log\" || :\n",
            shell_quote(&line)
        ));
        if let Some(log) = &self.fault_log {
            let text = log.to_str().expect("fault log path UTF-8");
            lines.push_str(&format!(
                "command printf '%s' {} >> {} || :\n",
                shell_quote(&line),
                shell_quote(text)
            ));
        }
        lines
    }

    fn render_statement(
        &mut self,
        statement: &Statement,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        self.record_site(site, statement_kind_name(statement))?;
        match statement {
            Statement::Run(command) => self.render_run_statement(command, None, site, buf),
            Statement::AssignFromCommand { var, command } => {
                self.render_run_statement(command, Some(var), site, buf)
            }
            Statement::Emit {
                value,
                newline,
                stderr,
            } => self.render_emit(value, *newline, *stderr, site, buf),
            Statement::WriteFile { path, content } => {
                self.render_checked_write(path, content, site, "write", buf)
            }
            Statement::FullDeviceWrite { content } => {
                self.render_full_device_write(content, site, buf)
            }
            Statement::WriteRuntimeValue {
                path,
                value,
                newline,
            } => self.render_write_runtime(path, value, *newline, site, buf),
            Statement::AppendLine { path, line } => {
                if line.contains('\0') || line.contains('\n') || line.contains('\r') {
                    return Err("append line must be one NUL-free line".into());
                }
                self.render_append_line(path, line, site, buf)
            }
            Statement::RecordArgvAndCwd { path } => self.render_record_argv_cwd(path, site, buf),
            Statement::TouchRuntimePath { path } => self.render_touch_runtime(path, site, buf),
            Statement::If {
                predicate,
                then_body,
                else_body,
            } => self.render_if_statement(predicate, then_body, else_body, site, buf),
            Statement::BoundedLoop {
                condition,
                limit,
                body,
            } => self.render_bounded_loop(condition, *limit, body, site, buf),
            Statement::EndlessLoop { body } => self.render_endless_loop(body, site, buf),
            Statement::ForEachLine {
                path,
                line_var,
                expected_lines,
                body,
            } => self.render_foreach_line(path, line_var, *expected_lines, body, site, buf),
            Statement::RequireDelimiter {
                path,
                delimiter,
                terminal,
            } => self.render_require_delimiter(path, delimiter, *terminal, site, buf),
            Statement::Assert { predicate, message } => {
                self.render_assert(predicate, message, site, buf)
            }
            Statement::Attempt { label } => self.render_attempt(label, site, buf),
            Statement::Marker { path, label } => {
                self.render_checked_write(path, label, site, "marker", buf)
            }
            Statement::Sleep { millis } => self.render_sleep(*millis, site, buf),
            Statement::Exit { code } => self.render_exit(*code, site, buf),
            Statement::ReadPidFile { var, path } => self.render_read_pid(path, var, site, buf),
            Statement::PipeHoldingDescendant { hold_ms } => {
                super::lifecycle::render_pipe_holding_descendant(self, *hold_ms, site, buf)
            }
            Statement::SentinelLauncher(launcher) => {
                super::lifecycle::render_sentinel_launcher(self, launcher, site, buf)
            }
        }
    }

    pub(super) fn render_body_function(
        &mut self,
        statements: &[Statement],
        parent_site: &str,
        suffix: &str,
    ) -> Result<String, String> {
        let child_prefix = format!("{parent_site}.{suffix}");
        let mut body = String::new();
        self.render_statements(statements, &child_prefix, &mut body)?;
        body.push_str(":\n");
        let name = format!("u41_body_{}_{}", fn_suffix(parent_site), suffix);
        self.defs.push(format!("{name}() {{\n{body}}}\n"));
        Ok(name)
    }
}

pub(super) fn indent(code: &str, spaces: usize) -> String {
    let pad = " ".repeat(spaces);
    code.lines()
        .map(|line| format!("{pad}{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// D15/M4: terminal statements are classified by a match with NO wildcard
/// arm, and include the launcher (which execs).
pub fn is_terminal(statement: &Statement) -> bool {
    match statement {
        Statement::Run(_)
        | Statement::AssignFromCommand { .. }
        | Statement::Emit { .. }
        | Statement::WriteFile { .. }
        | Statement::FullDeviceWrite { .. }
        | Statement::WriteRuntimeValue { .. }
        | Statement::AppendLine { .. }
        | Statement::RecordArgvAndCwd { .. }
        | Statement::TouchRuntimePath { .. }
        | Statement::If { .. }
        | Statement::BoundedLoop { .. }
        | Statement::ForEachLine { .. }
        | Statement::RequireDelimiter { .. }
        | Statement::Assert { .. }
        | Statement::Attempt { .. }
        | Statement::Marker { .. }
        | Statement::Sleep { .. }
        | Statement::ReadPidFile { .. }
        | Statement::PipeHoldingDescendant { .. } => false,
        Statement::EndlessLoop { .. } | Statement::Exit { .. } => true,
        Statement::SentinelLauncher(_) => true,
    }
}

/// Recursively test a statement list for a terminal statement inside any
/// nested body. Exhaustive over Statement with no wildcard arm.
pub fn contains_terminal(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| {
        if is_terminal(statement) {
            return true;
        }
        match statement {
            Statement::Run(_)
            | Statement::AssignFromCommand { .. }
            | Statement::Emit { .. }
            | Statement::WriteFile { .. }
            | Statement::FullDeviceWrite { .. }
            | Statement::WriteRuntimeValue { .. }
            | Statement::AppendLine { .. }
            | Statement::RecordArgvAndCwd { .. }
            | Statement::TouchRuntimePath { .. }
            | Statement::RequireDelimiter { .. }
            | Statement::Assert { .. }
            | Statement::Attempt { .. }
            | Statement::Marker { .. }
            | Statement::Sleep { .. }
            | Statement::ReadPidFile { .. }
            | Statement::PipeHoldingDescendant { .. }
            | Statement::EndlessLoop { .. }
            | Statement::Exit { .. }
            | Statement::SentinelLauncher(_) => false,
            Statement::If {
                then_body,
                else_body,
                ..
            } => contains_terminal(then_body) || contains_terminal(else_body),
            Statement::BoundedLoop { body, .. } | Statement::ForEachLine { body, .. } => {
                contains_terminal(body)
            }
        }
    })
}

/// Declared intended exit code, if the top-level fixture declares one.
pub(super) fn declared_exit(statements: &[Statement]) -> Option<u32> {
    statements.iter().find_map(|statement| match statement {
        Statement::Exit { code } => Some(u32::from(*code)),
        _ => None,
    })
}

/// Collect every declared/used user variable recursively so the generated
/// preamble can clear them before any statement (property e).
pub(super) fn collect_variables(statements: &[Statement], out: &mut Vec<String>) {
    fn push(out: &mut Vec<String>, name: String) {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    fn value_vars(value: &Value, out: &mut Vec<String>) {
        if let Value::Var(var) = value {
            push(out, var.shell_name());
        }
    }
    fn predicate_vars(predicate: &Predicate, out: &mut Vec<String>) {
        match predicate {
            Predicate::Equal(a, b) => {
                value_vars(a, out);
                value_vars(b, out);
            }
            Predicate::PidLive(v) => value_vars(v, out),
            Predicate::VariableNonEmpty(var) => push(out, var.shell_name()),
            Predicate::Not(inner) => predicate_vars(inner, out),
            Predicate::FileExists(_)
            | Predicate::RegularFile(_)
            | Predicate::NonEmpty(_)
            | Predicate::FileByteCount { .. }
            | Predicate::ArgEquals { .. }
            | Predicate::ArgCount(_)
            | Predicate::PatternMatchesFile { .. }
            | Predicate::FilesDiffer { .. }
            | Predicate::WorkingDirectoryEntry { .. } => {}
        }
    }
    fn command_vars(command: &CommandInvocation, out: &mut Vec<String>) {
        for arg in &command.args {
            match arg {
                CommandArg::Data(value) | CommandArg::RuntimePath(value) => value_vars(value, out),
                CommandArg::Path(_) | CommandArg::Device(_) => {}
            }
        }
    }
    for statement in statements {
        match statement {
            Statement::Run(command) => command_vars(command, out),
            Statement::AssignFromCommand { var, command } => {
                push(out, var.shell_name());
                command_vars(command, out);
            }
            Statement::Emit { value, .. } => value_vars(value, out),
            Statement::WriteRuntimeValue { value, .. } => value_vars(value, out),
            Statement::TouchRuntimePath { path } => value_vars(path, out),
            Statement::If {
                predicate,
                then_body,
                else_body,
            } => {
                predicate_vars(predicate, out);
                collect_variables(then_body, out);
                collect_variables(else_body, out);
            }
            Statement::BoundedLoop {
                condition, body, ..
            } => {
                predicate_vars(condition, out);
                collect_variables(body, out);
            }
            Statement::EndlessLoop { body } => collect_variables(body, out),
            Statement::ForEachLine { line_var, body, .. } => {
                push(out, line_var.shell_name());
                collect_variables(body, out);
            }
            Statement::Assert { predicate, .. } => predicate_vars(predicate, out),
            Statement::ReadPidFile { var, .. } => push(out, var.shell_name()),
            Statement::WriteFile { .. }
            | Statement::FullDeviceWrite { .. }
            | Statement::AppendLine { .. }
            | Statement::RecordArgvAndCwd { .. }
            | Statement::RequireDelimiter { .. }
            | Statement::Attempt { .. }
            | Statement::Marker { .. }
            | Statement::Sleep { .. }
            | Statement::Exit { .. }
            | Statement::PipeHoldingDescendant { .. }
            | Statement::SentinelLauncher(_) => {}
        }
    }
}

pub(super) fn fixture_kind_name(kind: FixtureKind) -> &'static str {
    match kind {
        FixtureKind::Tool => "Tool",
        FixtureKind::Probe => "Probe",
        FixtureKind::Checker => "Checker",
        FixtureKind::SleepingProbe => "SleepingProbe",
        FixtureKind::Python => "Python",
    }
}

/// Exhaustive statement-kind name match (no wildcard arm) for site manifests
/// and property controls.
pub fn statement_kind_name(statement: &Statement) -> &'static str {
    match statement {
        Statement::Run(_) => "Run",
        Statement::AssignFromCommand { .. } => "AssignFromCommand",
        Statement::Emit { .. } => "Emit",
        Statement::WriteFile { .. } => "WriteFile",
        Statement::FullDeviceWrite { .. } => "FullDeviceWrite",
        Statement::WriteRuntimeValue { .. } => "WriteRuntimeValue",
        Statement::AppendLine { .. } => "AppendLine",
        Statement::RecordArgvAndCwd { .. } => "RecordArgvAndCwd",
        Statement::TouchRuntimePath { .. } => "TouchRuntimePath",
        Statement::If { .. } => "If",
        Statement::BoundedLoop { .. } => "BoundedLoop",
        Statement::EndlessLoop { .. } => "EndlessLoop",
        Statement::ForEachLine { .. } => "ForEachLine",
        Statement::RequireDelimiter { .. } => "RequireDelimiter",
        Statement::Assert { .. } => "Assert",
        Statement::Attempt { .. } => "Attempt",
        Statement::Marker { .. } => "Marker",
        Statement::Sleep { .. } => "Sleep",
        Statement::Exit { .. } => "Exit",
        Statement::ReadPidFile { .. } => "ReadPidFile",
        Statement::PipeHoldingDescendant { .. } => "PipeHoldingDescendant",
        Statement::SentinelLauncher(_) => "SentinelLauncher",
    }
}

pub fn fn_suffix(site: &str) -> String {
    site.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

pub(super) fn validate_exit_code(code: u8) -> Result<(), String> {
    if code == 0 || i32::from(code) == FIXTURE_FAILURE_EXIT {
        return Err(format!(
            "declared exit code {code} is reserved/out of range"
        ));
    }
    Ok(())
}
