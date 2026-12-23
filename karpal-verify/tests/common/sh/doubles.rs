// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Private control-only doubles module. This file is included ONLY by
//! `tests/fixture_discipline.rs`; no other test source can reach these
//! builders. External command doubles are portable `/bin/sh` scripts and
//! builtin overrides are functions defined inside the control's own script.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use crate::common::sh::{FixtureKind, Statement, shell_quote};

pub fn write_command_double(path: &Path, body: &str) -> PathBuf {
    crate::common::sh::write_executable_content(path, &format!("#!/bin/sh\n{body}"))
}

/// Control-only helper: a harness-created executable whose shebang names an
/// unavailable interpreter (registered so the launcher may target it).
pub fn write_bad_interpreter_double(path: &Path, interpreter: &str) -> PathBuf {
    crate::common::sh::write_executable_content(path, &format!("#!{interpreter}\nexit 0\n"))
}

/// Write a test double that exits with `status`.
pub fn write_status_double(path: &Path, status: i32) -> PathBuf {
    write_command_double(path, &format!("exit {status}\n"))
}

/// Write a test double that emits `output` and exits with `status`.
pub fn write_output_double(path: &Path, output: &str, status: i32) -> PathBuf {
    write_command_double(
        path,
        &format!("printf '%s' {}\nexit {status}\n", shell_quote(output)),
    )
}

/// Write a double that fails only when it is invoked for a specific operation
/// (matched against its last argument), leaving attempt read-backs and other
/// cat operations unaffected.
pub fn write_scoped_status_double(path: &Path, match_last_arg: &str, status: i32) -> PathBuf {
    let real_cat = std::env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .map(|dir| Path::new(dir).join("cat"))
        .find(|candidate| candidate.is_file())
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| "cat".to_string());
    write_command_double(
        path,
        &format!(
            "last=; for a in \"$@\"; do last=$a; done\ncase \"$last\" in {})\n  exit {status}\n  ;;\nesac\nexec {} \"$@\"\n",
            shell_quote(match_last_arg),
            shell_quote(&real_cat)
        ),
    )
}

/// Write a double that executes the real command for paths not matching the
/// fault argument and emits `status` for the target operation.
pub fn write_scoped_cat_fail(path: &Path, match_last_arg: &str, status: i32) -> PathBuf {
    write_scoped_status_double(path, match_last_arg, status)
}

/// Typed control-only builtin override. The renderer emits the fixed override
/// function inside the control's own script; no free-form override text.
#[derive(Clone, Debug)]
pub enum BuiltinOverride {
    ReadFailAfter { successes: u32, status: u8 },
    ReadFailAlways { status: u8 },
    PrintfDropFormat { format: String },
    PrintfNoWriteAfter { writes: u32 },
    KillReturnStatus { status: u8 },
    KillRecordThenStatus { status: u8, marker: PathBuf },
}

fn tagged(code: &str, tag: &str, kind: &str) -> String {
    let mut out = String::new();
    for line in code.lines() {
        out.push_str(&format!("# karpal-u41-site {tag} {kind}\n{line}\n"));
    }
    out
}

fn render_override(
    override_spec: &BuiltinOverride,
    tag: &str,
    evidence: &Path,
) -> Result<String, String> {
    let mut body = String::new();
    let st = format!("_u41_ost_{}", tag);
    match override_spec {
        BuiltinOverride::ReadFailAlways { status } => {
            body.push_str("read() {\n");
            body.push_str(&format!("  return {status}\n"));
            body.push_str("}\n");
            Ok(tagged(&body, tag, "override-read"))
        }
        BuiltinOverride::ReadFailAfter { successes, status } => {
            body.push_str("read() {\n");
            body.push_str(&format!("  {st}=${{_u41_read_calls-0}}\n"));
            body.push_str(&format!("  if [ \"${{{st}}}\" -lt {successes} ]; then\n"));
            body.push_str(&format!("    _u41_read_calls=$(({st} + 1))\n"));
            body.push_str("    command read \"$@\"\n");
            body.push_str("    return $?\n");
            body.push_str("  fi\n");
            body.push_str(&format!("  return {status}\n"));
            body.push_str("}\n");
            Ok(tagged(&body, tag, "override-read"))
        }
        BuiltinOverride::PrintfDropFormat { format } => {
            let format_q = shell_quote(format);
            body.push_str("printf() {\n");
            body.push_str(
                "  case \"${2-}\" in fixture-failure:*) command printf \"$@\"; return $? ;; esac\n",
            );
            body.push_str(&format!(
                "  if [ \"${{1-}}\" = {format_q} ]; then return 0; fi\n"
            ));
            body.push_str("  command printf \"$@\"\n");
            body.push_str("}\n");
            Ok(tagged(&body, tag, "override-printf"))
        }
        BuiltinOverride::PrintfNoWriteAfter { writes } => {
            body.push_str("printf() {\n");
            body.push_str(
                "  case \"${2-}\" in fixture-failure:*) command printf \"$@\"; return $? ;; esac\n",
            );
            body.push_str(
                "  case \"${1-}\" in '%s\\n') : ;; *) command printf \"$@\"; return $? ;; esac\n",
            );
            body.push_str(&format!("  {st}=$(( ${{_u41_printf_calls-0}} + 1 ))\n"));
            body.push_str(&format!("  _u41_printf_calls=${{{st}}}\n"));
            body.push_str(&format!(
                "  if [ \"${{{st}}}\" -gt {writes} ]; then return 0; fi\n"
            ));
            body.push_str("  command printf \"$@\"\n");
            body.push_str("}\n");
            Ok(tagged(&body, tag, "override-printf"))
        }
        BuiltinOverride::KillReturnStatus { status } => {
            body.push_str("kill() {\n");
            body.push_str(&format!("  return {status}\n"));
            body.push_str("}\n");
            Ok(tagged(&body, tag, "override-kill"))
        }
        BuiltinOverride::KillRecordThenStatus { status, marker } => {
            if !marker.is_absolute()
                || !marker.starts_with(evidence)
                || marker
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                return Err(format!(
                    "override marker must be absolute under owned root: {}",
                    marker.display()
                ));
            }
            let text = marker
                .to_str()
                .ok_or_else(|| "override marker path is not UTF-8".to_string())?;
            let p_q = shell_quote(text);
            body.push_str("kill() {\n");
            body.push_str(&format!("  command printf 'called\\n' > {p_q}\n"));
            body.push_str(&format!("  return {status}\n"));
            body.push_str("}\n");
            Ok(tagged(&body, tag, "override-kill"))
        }
    }
}

/// Write a control fixture with typed builtin overrides defined inside its own
/// script. Used only by the discipline's controls.
pub fn write_override_fixture(
    path: &Path,
    kind: FixtureKind,
    identity: &str,
    evidence_dir: &Path,
    overrides: &[BuiltinOverride],
    statements: &[Statement],
) -> PathBuf {
    let (prologue, defs, main) =
        crate::common::sh::render_fixture_parts(kind, identity, evidence_dir, statements)
            .unwrap_or_else(|error| panic!("override control rejected: {error}"));
    let mut content = String::new();
    content.push_str("#!/bin/sh\n");
    content.push_str(&prologue);
    content.push_str("\n# karpal-fixture-discipline: generated-site-manifest-v3\n");
    for (index, spec) in overrides.iter().enumerate() {
        let tag = format!("ov{}", index + 1);
        let rendered = render_override(spec, &tag, evidence_dir)
            .unwrap_or_else(|error| panic!("override rejected: {error}"));
        content.push_str(&rendered);
    }
    if !defs.is_empty() {
        content.push_str(&defs);
        content.push('\n');
    }
    content.push_str(&main);
    content.push_str("# karpal-fixture-discipline: fixture end\n");
    crate::common::sh::write_executable_content(path, &content)
}
