#![allow(unused_variables)]
// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! D18 test-only variant registry. Every Statement, Predicate, CommandName,
//! Signal and Value variant has at least one sample, and the guard match has
//! NO wildcard arm so an unregistered variant fails to compile.

use std::fs;
use std::path::PathBuf;

use crate::common::sh::{
    CommandInvocation, CommandName, Device, FixtureKind, Predicate, SentinelLauncher,
    SentinelTarget, Signal, Statement, Value, Variable,
};

pub struct Ctx {
    pub existing: PathBuf,
    pub other: PathBuf,
    pub lines: PathBuf,
    pub delim: PathBuf,
    pub pid_file: PathBuf,
    pub missing: PathBuf,
    pub new_file: PathBuf,
    pub data_file: PathBuf,
    pub append_file: PathBuf,
    pub marker: PathBuf,
    pub argv: PathBuf,
    pub runtime: PathBuf,
    pub target: PathBuf,
    pub copy: PathBuf,
    pub new_dir: PathBuf,
    pub touched: PathBuf,
}

impl Ctx {
    pub fn new(ev: &std::path::Path) -> Self {
        let existing = ev.join("existing");
        fs::write(&existing, b"alpha\n").expect("existing");
        let other = ev.join("other");
        fs::write(&other, b"beta\n").expect("other");
        let lines = ev.join("lines");
        fs::write(&lines, b"one\ntwo\n").expect("lines");
        let delim = ev.join("delim");
        fs::write(&delim, b"head\nEND\ntail\n").expect("delim");
        let pid_file = ev.join("pid-file");
        fs::write(&pid_file, b"123\n").expect("pid file");
        let missing = ev.join("missing");
        let new_file = ev.join("new-file");
        let data_file = ev.join("data-file");
        let append_file = ev.join("append-file");
        let marker = ev.join("marker-file");
        let argv = ev.join("argv-file");
        let runtime = ev.join("runtime-file");
        let target = ev.join("registry-target.sh");
        if !target.exists() {
            crate::common::sh::write_fixture(
                &target,
                FixtureKind::Tool,
                "registry-target",
                ev,
                &[Statement::Emit {
                    value: Value::Lit("target\n".into()),
                    newline: false,
                    stderr: false,
                }],
            );
        }
        let copy = ev.join("copy-file");
        let new_dir = ev.join("new-dir");
        let touched = ev.join("touched-file");
        Self {
            existing,
            other,
            lines,
            delim,
            pid_file,
            missing,
            new_file,
            data_file,
            append_file,
            marker,
            argv,
            runtime,
            target,
            copy,
            new_dir,
            touched,
        }
    }
}

macro_rules! statement_registry_impl {
    ($($pat:pat => $ctor:expr),* $(,)?) => {
        #[allow(unused_variables)]
        pub fn statement_samples(ctx: &Ctx, data: &str) -> Vec<Statement> {
            let p = SamplePaths::from(ctx, data);
            vec![ $( { let _ = stringify!($pat); ($ctor)(&p) } ),* ]
        }

        pub fn statement_sample_for(selector: &Statement, ctx: &Ctx, data: &str) -> Vec<Statement> {
            let p = SamplePaths::from(ctx, data);
            match selector {
                $( $pat => vec![($ctor)(&p)], )*
            }
        }

        pub fn statement_variant_names() -> Vec<&'static str> {
            vec![ $( stringify!($pat) ),* ]
        }
    };
}

struct SamplePaths<'a> {
    ctx: &'a Ctx,
    data: &'a str,
    launcher: SentinelLauncher,
}

impl<'a> SamplePaths<'a> {
    fn from(ctx: &'a Ctx, data: &'a str) -> Self {
        let launcher = SentinelLauncher::new(
            "karpal-reg",
            SentinelTarget::VerifiedFixture(ctx.target.clone()),
        )
        .expect("launcher")
        .with_marker("m", "keep\n")
        .expect("marker")
        .with_record_name("sentinel-path")
        .expect("record");
        Self {
            ctx,
            data,
            launcher,
        }
    }
}

statement_registry_impl! {
    Statement::Run(_) => |p: &SamplePaths<'_>| Statement::Run(CommandInvocation::new(CommandName::Cat).path(&p.ctx.existing)),
    Statement::AssignFromCommand { .. } => |p: &SamplePaths<'_>| Statement::AssignFromCommand {
        var: Variable::new("captured").expect("var"),
        command: CommandInvocation::new(CommandName::Cat).path(&p.ctx.existing),
    },
    Statement::Emit { .. } => |p: &SamplePaths<'_>| Statement::Emit {
        value: Value::Lit(p.data.to_string()),
        newline: false,
        stderr: false,
    },
    Statement::WriteFile { .. } => |p: &SamplePaths<'_>| Statement::WriteFile {
        path: p.ctx.data_file.clone(),
        content: p.data.to_string(),
    },
    Statement::FullDeviceWrite { .. } => |p: &SamplePaths<'_>| Statement::FullDeviceWrite {
        content: p.data.to_string(),
    },
    Statement::WriteRuntimeValue { .. } => |p: &SamplePaths<'_>| Statement::WriteRuntimeValue {
        path: p.ctx.runtime.clone(),
        value: Value::Pid,
        newline: true,
    },
    Statement::AppendLine { .. } => |p: &SamplePaths<'_>| Statement::AppendLine {
        path: p.ctx.append_file.clone(),
        line: p.data.replace(['\n', '\r', '\0'], " "),
    },
    Statement::RecordArgvAndCwd { .. } => |p: &SamplePaths<'_>| Statement::RecordArgvAndCwd {
        path: p.ctx.argv.clone(),
    },
    Statement::TouchRuntimePath { .. } => |p: &SamplePaths<'_>| Statement::TouchRuntimePath {
        path: Value::Lit(p.ctx.touched.to_string_lossy().into_owned()),
    },
    Statement::If { .. } => |p: &SamplePaths<'_>| Statement::If {
        predicate: Predicate::ArgEquals { index: 1, value: "go".into() },
        then_body: vec![Statement::Emit { value: Value::Lit("T".into()), newline: false, stderr: false }],
        else_body: vec![Statement::Emit { value: Value::Lit("F".into()), newline: false, stderr: false }],
    },
    Statement::BoundedLoop { .. } => |p: &SamplePaths<'_>| Statement::BoundedLoop {
        condition: Predicate::FileExists(p.ctx.missing.clone()),
        limit: 2,
        body: vec![Statement::Sleep { millis: 1 }],
    },
    Statement::EndlessLoop { .. } => |p: &SamplePaths<'_>| Statement::EndlessLoop {
        body: vec![Statement::Sleep { millis: 1 }],
    },
    Statement::ForEachLine { .. } => |p: &SamplePaths<'_>| Statement::ForEachLine {
        path: p.ctx.lines.clone(),
        line_var: Variable::new("line").expect("var"),
        expected_lines: Some(2),
        body: vec![Statement::Emit { value: Value::Var(Variable::new("line").expect("var")), newline: true, stderr: false }],
    },
    Statement::RequireDelimiter { .. } => |p: &SamplePaths<'_>| Statement::RequireDelimiter {
        path: p.ctx.delim.clone(),
        delimiter: "END".into(),
        terminal: false,
    },
    Statement::Assert { .. } => |p: &SamplePaths<'_>| Statement::Assert {
        predicate: Predicate::Equal(Value::Lit(p.data.to_string()), Value::Lit(p.data.to_string())),
        message: p.data.to_string(),
    },
    Statement::Attempt { .. } => |p: &SamplePaths<'_>| Statement::Attempt {
        label: p.data.replace(['\n', '\r', '\0'], " "),
    },
    Statement::Marker { .. } => |p: &SamplePaths<'_>| Statement::Marker {
        path: p.ctx.marker.clone(),
        label: p.data.to_string(),
    },
    Statement::Sleep { .. } => |p: &SamplePaths<'_>| Statement::Sleep { millis: 1 },
    Statement::Exit { .. } => |p: &SamplePaths<'_>| Statement::Exit { code: 3 },
    Statement::ReadPidFile { .. } => |p: &SamplePaths<'_>| Statement::ReadPidFile {
        var: Variable::new("pid").expect("var"),
        path: p.ctx.pid_file.clone(),
    },
    Statement::PipeHoldingDescendant { .. } => |p: &SamplePaths<'_>| Statement::PipeHoldingDescendant { hold_ms: 1 },
    Statement::SentinelLauncher(_) => |p: &SamplePaths<'_>| Statement::SentinelLauncher(p.launcher.clone()),
}

macro_rules! predicate_registry_impl {
    ($($pat:pat => $ctor:expr),* $(,)?) => {
        #[allow(unused_variables)]
        pub fn predicate_samples(ctx: &Ctx, data: &str) -> Vec<Predicate> {
            let p = SamplePaths::from(ctx, data);
            vec![ $( { let _ = stringify!($pat); ($ctor)(&p) } ),* ]
        }
        pub fn predicate_variant_names() -> Vec<&'static str> {
            vec![ $( stringify!($pat) ),* ]
        }
    };
}

predicate_registry_impl! {
    Predicate::FileExists(_) => |p: &SamplePaths<'_>| Predicate::FileExists(p.ctx.existing.clone()),
    Predicate::RegularFile(_) => |p: &SamplePaths<'_>| Predicate::RegularFile(p.ctx.existing.clone()),
    Predicate::NonEmpty(_) => |p: &SamplePaths<'_>| Predicate::NonEmpty(p.ctx.existing.clone()),
    Predicate::FileByteCount { .. } => |p: &SamplePaths<'_>| Predicate::FileByteCount { path: p.ctx.existing.clone(), count: 6 },
    Predicate::Equal(_, _) => |p: &SamplePaths<'_>| Predicate::Equal(Value::Lit(p.data.to_string()), Value::Lit(p.data.to_string())),
    Predicate::ArgEquals { .. } => |p: &SamplePaths<'_>| Predicate::ArgEquals { index: 1, value: p.data.to_string() },
    Predicate::ArgCount(_) => |p: &SamplePaths<'_>| Predicate::ArgCount(1),
    Predicate::PatternMatchesFile { .. } => |p: &SamplePaths<'_>| Predicate::PatternMatchesFile { pattern: "alpha".into(), path: p.ctx.existing.clone() },
    Predicate::VariableNonEmpty(_) => |p: &SamplePaths<'_>| Predicate::VariableNonEmpty(Variable::new("declared").expect("var")),
    Predicate::PidLive(_) => |p: &SamplePaths<'_>| Predicate::PidLive(Value::Pid),
    Predicate::FilesDiffer { .. } => |p: &SamplePaths<'_>| Predicate::FilesDiffer { before: p.ctx.existing.clone(), after: p.ctx.other.clone() },
    Predicate::WorkingDirectoryEntry { .. } => |p: &SamplePaths<'_>| Predicate::WorkingDirectoryEntry { name: "existing".into() },
    Predicate::Not(_) => |p: &SamplePaths<'_>| Predicate::Not(Box::new(Predicate::FileExists(p.ctx.missing.clone()))),
}

macro_rules! value_registry_impl {
    ($($pat:pat => $ctor:expr),* $(,)?) => {
        #[allow(unused_variables)]
        pub fn value_samples(ctx: &Ctx, data: &str) -> Vec<Value> {
            let p = SamplePaths::from(ctx, data);
            vec![ $( { let _ = stringify!($pat); ($ctor)(&p) } ),* ]
        }
        pub fn value_variant_names() -> Vec<&'static str> {
            vec![ $( stringify!($pat) ),* ]
        }
    };
}

value_registry_impl! {
    Value::Lit(_) => |p: &SamplePaths<'_>| Value::Lit(p.data.to_string()),
    Value::Var(_) => |p: &SamplePaths<'_>| Value::Var(Variable::new("declared").expect("var")),
    Value::Pos(_) => |p: &SamplePaths<'_>| Value::Pos(1),
    Value::Pid => |p: &SamplePaths<'_>| Value::Pid,
    Value::Evidence => |p: &SamplePaths<'_>| Value::Evidence,
    Value::Pwd => |p: &SamplePaths<'_>| Value::Pwd,
}

macro_rules! signal_registry_impl {
    ($($pat:pat => $ctor:expr),* $(,)?) => {
        #[allow(unused_variables)]
        pub fn signal_samples() -> Vec<Signal> {
            vec![ $( { let _ = stringify!($pat); ($ctor)() } ),* ]
        }
        pub fn signal_variant_names() -> Vec<&'static str> {
            vec![ $( stringify!($pat) ),* ]
        }
    };
}

signal_registry_impl! {
    Signal::Zero => | | Signal::Zero,
    Signal::Hup => | | Signal::Hup,
    Signal::Int => | | Signal::Int,
    Signal::Quit => | | Signal::Quit,
    Signal::Term => | | Signal::Term,
    Signal::Kill => | | Signal::Kill,
    Signal::Usr1 => | | Signal::Usr1,
    Signal::Usr2 => | | Signal::Usr2,
}

macro_rules! command_registry_impl {
    ($($pat:pat => $ctor:expr),* $(,)?) => {
        #[allow(unused_variables)]
        pub fn command_samples(ctx: &Ctx) -> Vec<(CommandName, CommandInvocation)> {
            let p = SamplePaths::from(ctx, "sample");
            vec![ $( { let _ = stringify!($pat); ($ctor)(&p) } ),* ]
        }
    };
}

command_registry_impl! {
    CommandName::Cat => |p: &SamplePaths<'_>| (CommandName::Cat, CommandInvocation::new(CommandName::Cat).path(&p.ctx.existing)),
    CommandName::Ls => |p: &SamplePaths<'_>| (CommandName::Ls, CommandInvocation::new(CommandName::Ls).path(&p.ctx.existing)),
    CommandName::Wc => |p: &SamplePaths<'_>| (CommandName::Wc, CommandInvocation::new(CommandName::Wc).path(&p.ctx.existing)),
    CommandName::Head => |p: &SamplePaths<'_>| (CommandName::Head, CommandInvocation::new(CommandName::Head).lit("-c").lit("1").device(Device::DevZero)),
    CommandName::Tr => |p: &SamplePaths<'_>| (CommandName::Tr, CommandInvocation::new(CommandName::Tr).lit("a").lit("b")),
    CommandName::Grep => |p: &SamplePaths<'_>| (CommandName::Grep, CommandInvocation::new(CommandName::Grep).lit("alpha").path(&p.ctx.existing)),
    CommandName::Cmp => |p: &SamplePaths<'_>| (CommandName::Cmp, CommandInvocation::new(CommandName::Cmp).path(&p.ctx.existing).path(&p.ctx.other)),
    CommandName::Touch => |p: &SamplePaths<'_>| (CommandName::Touch, CommandInvocation::new(CommandName::Touch).path(&p.ctx.new_file)),
    CommandName::Mkdir => |p: &SamplePaths<'_>| (CommandName::Mkdir, CommandInvocation::new(CommandName::Mkdir).path(&p.ctx.new_dir)),
    CommandName::Cp => |p: &SamplePaths<'_>| (CommandName::Cp, CommandInvocation::new(CommandName::Cp).path(&p.ctx.existing).path(&p.ctx.copy)),
    CommandName::Basename => |p: &SamplePaths<'_>| (CommandName::Basename, CommandInvocation::new(CommandName::Basename).path(&p.ctx.existing)),
    CommandName::Sleep => |p: &SamplePaths<'_>| (CommandName::Sleep, CommandInvocation::new(CommandName::Sleep).lit("0.001")),
    CommandName::Kill(_) => |p: &SamplePaths<'_>| (CommandName::Kill(Signal::Zero), CommandInvocation::new(CommandName::Kill(Signal::Zero)).lit("1")),
}

pub fn kill_samples() -> Vec<(CommandName, CommandInvocation)> {
    signal_samples()
        .into_iter()
        .map(|signal| {
            let command = CommandName::Kill(signal);
            (command, CommandInvocation::new(command).lit("1"))
        })
        .collect()
}

/// Every variant classification uses this exhaustive match (no wildcard).
pub fn command_kind_name(name: CommandName) -> &'static str {
    match name {
        CommandName::Cat => "Cat",
        CommandName::Ls => "Ls",
        CommandName::Wc => "Wc",
        CommandName::Head => "Head",
        CommandName::Tr => "Tr",
        CommandName::Grep => "Grep",
        CommandName::Cmp => "Cmp",
        CommandName::Touch => "Touch",
        CommandName::Mkdir => "Mkdir",
        CommandName::Cp => "Cp",
        CommandName::Basename => "Basename",
        CommandName::Sleep => "Sleep",
        CommandName::Kill(_) => "Kill",
    }
}
