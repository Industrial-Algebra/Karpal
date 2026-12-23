// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Fixture helper for tests that spawn `/bin/sh` or Python fixture scripts.
//!
//! U41 Stage A5: fixture bodies are typed statements rendered by this
//! directory module (`language` core types, `emitters`, `predicates`,
//! `control`, `lifecycle`, `python`). Caller strings appear only as
//! shell-quoted arguments through [`shell_quote`]; the generator is the only
//! code that emits shell syntax. Control-only doubles live in `doubles.rs`,
//! included only by the controls test file.

#![allow(dead_code)]

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use crate::common::fixture::{self, OwnedFixtureDir};
use karpal_verify::{CommandKind, InvocationPlan};

mod control;
mod emitters;
pub mod language;
pub mod lifecycle;
mod predicates;
pub mod python;

#[allow(unused_imports)]
pub use language::{
    Arg, CommandArg, CommandInvocation, CommandName, Device, FX_PID_MAX, Predicate, Redirections,
    SentinelLauncher, SentinelTarget, Signal, Statement, Value, Variable, contains_terminal,
    fn_suffix, is_terminal, statement_kind_name, var,
};
#[allow(unused_imports)]
pub use python::{
    PYTHON_FIXTURE_FIRST_LINE_RECORD, PYTHON_FIXTURE_RECORD_PREFIX, PythonStmt, render_python,
};

/// Exit status reserved for discipline failures.
pub const FIXTURE_FAILURE_EXIT: i32 = 97;

/// D11: Python fixtures use intended nonzero exit codes from this value up,
/// avoiding the interpreter's own 1 and 2 statuses, and never 97.
pub const PYTHON_FIXTURE_MIN_INTENDED_EXIT: i32 = 3;

/// D1: the single permitted kinds of fixture script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixtureKind {
    Tool,
    Probe,
    Checker,
    SleepingProbe,
    Python,
}

/// Quote a value as one POSIX shell single-quoted word.
pub fn shell_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn validate_identity(identity: &str) -> Result<(), String> {
    if identity.is_empty() {
        return Err("fixture identity must not be empty".into());
    }
    if identity.contains('\0') {
        return Err("fixture identity contains NUL".into());
    }
    if identity.contains('\n') || identity.contains('\r') {
        return Err("fixture identity must be one line".into());
    }
    Ok(())
}

fn check_evidence_dir(evidence_dir: &Path) -> Result<(), String> {
    if !evidence_dir.is_absolute() {
        return Err(format!(
            "fixture evidence directory must be absolute: {}",
            evidence_dir.display()
        ));
    }
    let text = evidence_dir.to_str().ok_or_else(|| {
        format!(
            "evidence directory is not UTF-8: {}",
            evidence_dir.display()
        )
    })?;
    if text.contains('\0') {
        return Err("evidence directory contains NUL".into());
    }
    if text.contains('\n') || text.contains('\r') {
        return Err("evidence directory must be one line".into());
    }
    Ok(())
}

/// The shared shell prologue. `@ID@`, `@EVIDENCE@` and `@CR@` are replaced
/// with the quoted identity, quoted evidence path and literal carriage return.
const PROLOGUE_TEMPLATE: &str = r#####"# karpal-fixture-discipline: shared shell prologue v5
u41_encode_breaks() {
  U41_ENCODED=
  u41_e_rest=${1-}
  while :; do
    case $u41_e_rest in
      *'
'*)
        u41_e_head=${u41_e_rest%%'
'*}
        U41_ENCODED="${U41_ENCODED}${u41_e_head}\\n"
        u41_e_rest=${u41_e_rest#*'
'}
        ;;
      *)
        break
        ;;
    esac
  done
  u41_e_rest="${U41_ENCODED}${u41_e_rest}"
  U41_ENCODED=
  while :; do
    case $u41_e_rest in
      *'@CR@'*)
        u41_e_head=${u41_e_rest%%'@CR@'*}
        U41_ENCODED="${U41_ENCODED}${u41_e_head}\\r"
        u41_e_rest=${u41_e_rest#*'@CR@'}
        ;;
      *)
        break
        ;;
    esac
  done
  U41_ENCODED="${U41_ENCODED}${u41_e_rest}"
}
fx() {
  u41_fx_message=
  for u41_fx_part in "$@"; do
    u41_fx_message="${u41_fx_message}${u41_fx_part}"
  done
  [ -n "${u41_fx_message}" ] || u41_fx_message='unspecified failure'
  u41_encode_breaks "$u41_fx_message"
  u41_fx_message=$U41_ENCODED
  u41_fx_record="fixture-failure: ${FX_IDENTITY-unknown}: ${u41_fx_message}"
  if [ -n "${FX_FAILURES_FILE-}" ]; then
    command printf '%s\n' "$u41_fx_record" >> "$FX_FAILURES_FILE" 2>/dev/null || :
  fi
  command printf '%s\n' "$u41_fx_record" >&2 || :
  FX_FAILURE_EMITTED=1
  exit 97
}
FX_IDENTITY=@ID@
FX_EVIDENCE_DIR=@EVIDENCE@
case ${FX_EVIDENCE_DIR-} in
  /*) ;;
  *) exit 97 ;;
esac
[ -d "$FX_EVIDENCE_DIR" ] || exit 97
FX_OWNED_ROOT="$FX_EVIDENCE_DIR"
FX_FAILURES_FILE="$FX_OWNED_ROOT/fixture-failures.log"
FX_DECLARED_EXIT=
FX_FAILURE_EMITTED=0
U41_NUMBER=0
U41_COUNT=0
U41_PID=0
U41_CMP=0
U41_READ_BYTES=0
U41_READ_STATUS=0
U41_READ_LINE=
U41_READ_SEQ=0
U41_ENCODED=
u41_parse_uint() {
  u41_raw=${1-}
  u41_norm=$u41_raw
  while :; do
    case $u41_norm in
      [[:space:]]*) u41_norm=${u41_norm#?} ;;
      *) break ;;
    esac
  done
  while :; do
    case $u41_norm in
      *[[:space:]]) u41_norm=${u41_norm%?} ;;
      *) break ;;
    esac
  done
  [ -n "$u41_norm" ] || fx 'not a decimal integer: ' "$u41_raw"
  case $u41_norm in
    *[!0-9]*) fx 'not a decimal integer: ' "$u41_raw" ;;
  esac
  while :; do
    case $u41_norm in
      0?*) u41_norm=${u41_norm#0} ;;
      *) break ;;
    esac
  done
  if [ "${#u41_norm}" -gt 18 ]; then
    fx 'integer out of range: ' "$u41_raw"
  fi
  U41_NUMBER=$u41_norm
}
u41_compare_uint() {
  u41_cmp_a=${1-}
  u41_cmp_b=${2-}
  u41_parse_uint "$u41_cmp_a"
  u41_left=$U41_NUMBER
  u41_parse_uint "$u41_cmp_b"
  u41_right=$U41_NUMBER
  if [ "$u41_left" -eq "$u41_right" ]; then
    U41_CMP=0
  elif [ "$u41_left" -lt "$u41_right" ]; then
    U41_CMP=-1
  else
    U41_CMP=1
  fi
}
u41_uint_eq() { u41_compare_uint "${1-}" "${2-}"; [ "$U41_CMP" -eq 0 ]; }
u41_uint_ne() { u41_compare_uint "${1-}" "${2-}"; [ "$U41_CMP" -ne 0 ]; }
u41_uint_lt() { u41_compare_uint "${1-}" "${2-}"; [ "$U41_CMP" -lt 0 ]; }
u41_uint_le() { u41_compare_uint "${1-}" "${2-}"; [ "$U41_CMP" -le 0 ]; }
u41_uint_gt() { u41_compare_uint "${1-}" "${2-}"; [ "$U41_CMP" -gt 0 ]; }
u41_uint_ge() { u41_compare_uint "${1-}" "${2-}"; [ "$U41_CMP" -ge 0 ]; }
u41_parse_pid() {
  u41_pid_src=${1-}
  u41_parse_uint "$u41_pid_src"
  U41_PID=$U41_NUMBER
  [ "$U41_PID" != 0 ] || fx 'pid must be a positive decimal integer: ' "$u41_pid_src"
  if u41_uint_gt "$U41_PID" 2147483647; then
    fx 'pid out of range (max 2147483647): ' "$U41_PID"
  fi
}
u41_read_count() {
  u41_rc_path=${1-}
  U41_READ_SEQ=$((U41_READ_SEQ + 1))
  u41_rc_raw="$FX_EVIDENCE_DIR/.u41-count-$$-$U41_READ_SEQ"
  u41_rc_scrub="${u41_rc_raw}-scrub"
  u41_rc_st=0
  wc -c < "$u41_rc_path" > "$u41_rc_raw" || u41_rc_st=$?
  if [ "$u41_rc_st" != 0 ]; then
    rm -f "$u41_rc_raw" "$u41_rc_scrub"
    fx 'byte count failed: ' "$u41_rc_path" ' status ' "$u41_rc_st"
  fi
  u41_rc_st=0
  tr -d '0-9 \t\n' < "$u41_rc_raw" > "$u41_rc_scrub" || u41_rc_st=$?
  if [ "$u41_rc_st" != 0 ]; then
    rm -f "$u41_rc_raw" "$u41_rc_scrub"
    fx 'byte count validation failed: ' "$u41_rc_path" ' status ' "$u41_rc_st"
  fi
  if [ -s "$u41_rc_scrub" ]; then
    rm -f "$u41_rc_raw" "$u41_rc_scrub"
    fx 'byte count is not a decimal integer: ' "$u41_rc_path"
  fi
  u41_rc_st=0
  u41_rc_value=$(cat "$u41_rc_raw") || u41_rc_st=$?
  rm -f "$u41_rc_raw" "$u41_rc_scrub"
  if [ "$u41_rc_st" != 0 ]; then
    fx 'byte count read failed: ' "$u41_rc_path" ' status ' "$u41_rc_st"
  fi
  u41_parse_uint "$u41_rc_value"
  U41_COUNT=$U41_NUMBER
}
u41_check_no_nul() {
  u41_nn_path=${1-}
  u41_nn_label=${2-}
  u41_read_count "$u41_nn_path"
  u41_nn_orig=$U41_COUNT
  U41_READ_SEQ=$((U41_READ_SEQ + 1))
  u41_nn_scratch="$FX_EVIDENCE_DIR/.u41-nul-$$-$U41_READ_SEQ"
  u41_nn_st=0
  tr -d '\000' < "$u41_nn_path" > "$u41_nn_scratch" || u41_nn_st=$?
  if [ "$u41_nn_st" != 0 ]; then
    rm -f "$u41_nn_scratch"
    fx 'NUL validation failed: ' "$u41_nn_path" ' status ' "$u41_nn_st"
  fi
  u41_read_count "$u41_nn_scratch"
  u41_nn_clean=$U41_COUNT
  rm -f "$u41_nn_scratch"
  if ! u41_uint_eq "$u41_nn_orig" "$u41_nn_clean"; then
    fx "$u41_nn_label" ' contains NUL byte: ' "$u41_nn_path"
  fi
}
u41_read_record() {
  U41_READ_LINE=
  U41_READ_STATUS=0
  IFS= read -r U41_READ_LINE || U41_READ_STATUS=$?
  if [ "$U41_READ_STATUS" = 0 ]; then
    U41_READ_BYTES=$((U41_READ_BYTES + ${#U41_READ_LINE} + 1))
    return 0
  fi
  if [ "$U41_READ_STATUS" = 1 ]; then
    if [ -n "$U41_READ_LINE" ]; then
      U41_READ_BYTES=$((U41_READ_BYTES + ${#U41_READ_LINE}))
      return 0
    fi
    return 1
  fi
  fx 'read failed with status ' "$U41_READ_STATUS"
}
u41_check_consumed() {
  u41_cc_path=${1-}
  u41_cc_label=${2-}
  u41_read_count "$u41_cc_path"
  if ! u41_uint_eq "$U41_COUNT" "$U41_READ_BYTES"; then
    fx "$u41_cc_label" ' bytes not fully consumed: ' "$u41_cc_path" ' consumed ' "$U41_READ_BYTES" ' total ' "$U41_COUNT"
  fi
}
u41_check_path() {
  u41_cp_path=${1-}
  case $u41_cp_path in
    /*) ;;
    *) fx 'path is not absolute: ' "$u41_cp_path" ;;
  esac
  case $u41_cp_path in
    *'
'*|*'@CR@'*) fx 'path contains line break: ' "$u41_cp_path" ;;
  esac
  case "/$u41_cp_path/" in
    */../*) fx 'path contains traversal component: ' "$u41_cp_path" ;;
  esac
  case $u41_cp_path in
    "$FX_OWNED_ROOT"|"$FX_OWNED_ROOT"/*) ;;
    *) fx 'path is outside owned root: ' "$u41_cp_path" ;;
  esac
  u41_cp_rest=${u41_cp_path#"$FX_OWNED_ROOT"}
  u41_cp_prefix=$FX_OWNED_ROOT
  while [ -n "$u41_cp_rest" ]; do
    u41_cp_rest=${u41_cp_rest#/}
    u41_cp_seg=${u41_cp_rest%%/*}
    if [ -z "$u41_cp_seg" ]; then break; fi
    u41_cp_prefix="$u41_cp_prefix/$u41_cp_seg"
    if [ -L "$u41_cp_prefix" ]; then
      fx 'path traverses symlink component: ' "$u41_cp_path"
    fi
    case $u41_cp_rest in
      */*) u41_cp_rest=${u41_cp_rest#*/} ;;
      *) u41_cp_rest= ;;
    esac
  done
}
u41_check_shebang() {
  u41_sb_path=${1-}
  U41_READ_BYTES=0
  u41_sb_line=
  if u41_read_record < "$u41_sb_path"; then
    u41_sb_line=$U41_READ_LINE
  fi
  case $u41_sb_line in
    '#!'*)
      u41_sb_rest=${u41_sb_line#'#!'}
      u41_sb_interp=${u41_sb_rest%% *}
      case $u41_sb_interp in
        /*) ;;
        *) fx 'sentinel target has non-absolute interpreter: ' "$u41_sb_path" ;;
      esac
      if [ ! -x "$u41_sb_interp" ]; then
        fx 'sentinel target unavailable (missing interpreter): ' "$u41_sb_path" ' interpreter ' "$u41_sb_interp"
      fi
      ;;
  esac
}
fx_on_exit() {
  fx_trap_status=$?
  trap - EXIT
  if [ "$fx_trap_status" != 0 ]; then
    if [ "${FX_FAILURE_EMITTED-0}" = 1 ]; then
      exit "$fx_trap_status"
    fi
    if [ -n "${FX_DECLARED_EXIT-}" ] && [ "${FX_DECLARED_EXIT-}" = "$fx_trap_status" ]; then
      exit "$fx_trap_status"
    fi
    fx 'status ' "$fx_trap_status"
  fi
  exit 0
}
trap fx_on_exit EXIT
(set -e) 2>/dev/null || fx 'shell lacks option -e'
set -e
(set -u) 2>/dev/null || fx 'shell lacks option -u'
set -u
# karpal-fixture-discipline: prologue end"#####;

fn prologue(identity: &str, evidence_dir: &Path) -> String {
    let id = shell_quote(identity);
    let evidence = shell_quote(evidence_dir.to_str().expect("evidence dir UTF-8"));
    PROLOGUE_TEMPLATE
        .replace("@ID@", &id)
        .replace("@EVIDENCE@", &evidence)
        .replace("@CR@", "\r")
}

/// Add the typed automatic probe-attempt prefix (single source; the renderer
/// no longer duplicates it).
pub(crate) fn validate_probe_statements(
    kind: FixtureKind,
    statements: &[Statement],
) -> Vec<Statement> {
    if matches!(kind, FixtureKind::Probe | FixtureKind::SleepingProbe) {
        let mut prefix = Vec::new();
        for (flag, label) in [
            ("--version", "probe --version"),
            ("-version", "probe -version"),
        ] {
            prefix.push(Statement::If {
                predicate: Predicate::ArgEquals {
                    index: 1,
                    value: flag.to_string(),
                },
                then_body: vec![Statement::Attempt {
                    label: label.to_string(),
                }],
                else_body: Vec::new(),
            });
        }
        prefix.extend(statements.iter().cloned());
        prefix
    } else {
        statements.to_vec()
    }
}

/// Render the generated shell pieces for controls that prepend typed
/// override definitions. Internal to the typed generator.
#[doc(hidden)]
pub fn render_fixture_parts(
    kind: FixtureKind,
    identity: &str,
    evidence_dir: &Path,
    statements: &[Statement],
) -> Result<(String, String, String), String> {
    validate_identity(identity)?;
    check_evidence_dir(evidence_dir)?;
    if kind == FixtureKind::Python {
        return Err("Python fixtures use write_python_fixture".into());
    }
    let effective = validate_probe_statements(kind, statements);
    let mut renderer = language::Renderer::new(identity, evidence_dir, kind);
    renderer.set_intended_exit(&effective);
    let mut variables = Vec::new();
    language::collect_variables(&effective, &mut variables);
    let mut main_body = String::new();
    if !variables.is_empty() {
        main_body.push_str("# karpal-fixture-discipline: declared variables cleared\n");
        for variable in variables {
            main_body.push_str(&format!("{variable}=\n"));
        }
    }
    renderer.render_statements(&effective, "s", &mut main_body)?;
    let defs = renderer.defs.join("\n");
    Ok((prologue(identity, evidence_dir), defs, main_body))
}

fn render_shell_fixture(
    kind: FixtureKind,
    identity: &str,
    evidence_dir: &Path,
    statements: &[Statement],
    shebang: bool,
) -> Result<String, String> {
    let (prologue, defs, main_body) =
        render_fixture_parts(kind, identity, evidence_dir, statements)?;
    let mut content = String::new();
    if shebang {
        content.push_str("#!/bin/sh\n");
    }
    content.push_str(&prologue);
    content.push_str("\n# karpal-fixture-discipline: generated-site-manifest-v3\n");
    if !defs.is_empty() {
        content.push_str(&defs);
        content.push('\n');
    }
    content.push_str(&main_body);
    content.push_str("# karpal-fixture-discipline: fixture end\n");
    Ok(content)
}

/// Render a fixture program to its shell text.
pub fn render_fixture_program(
    kind: FixtureKind,
    identity: &str,
    evidence_dir: &Path,
    statements: &[Statement],
) -> Result<String, String> {
    render_shell_fixture(kind, identity, evidence_dir, statements, true)
}

/// Single way to write an executable shell fixture script from typed
/// statements.
pub fn write_fixture(
    path: &Path,
    kind: FixtureKind,
    identity: &str,
    evidence_dir: &Path,
    statements: &[Statement],
) -> PathBuf {
    let content = render_fixture_program(kind, identity, evidence_dir, statements)
        .unwrap_or_else(|error| panic!("fixture program rejected for {}: {error}", path.display()));
    write_executable_content(path, &content)
}

/// Single way to build an inline shell fixture body from typed statements.
pub fn build_inline_fixture(
    kind: FixtureKind,
    identity: &str,
    evidence_dir: &Path,
    statements: &[Statement],
) -> String {
    render_shell_fixture(kind, identity, evidence_dir, statements, false)
        .unwrap_or_else(|error| panic!("inline fixture program rejected: {error}"))
}

/// Render a Python fixture program to text, validating identity and statuses.
pub fn render_python_program(
    identity: &str,
    evidence_dir: &Path,
    statements: &[PythonStmt],
) -> Result<String, String> {
    validate_identity(identity)?;
    check_evidence_dir(evidence_dir)?;
    render_python(identity, evidence_dir, statements)
}

/// Write a Python fixture from typed statements.
pub fn write_python_fixture(
    path: &Path,
    identity: &str,
    evidence_dir: &Path,
    statements: &[PythonStmt],
) -> PathBuf {
    let content = render_python_program(identity, evidence_dir, statements)
        .unwrap_or_else(|error| panic!("python fixture rejected for {}: {error}", path.display()));
    write_executable_content(path, &content)
}

/// Build an inline Python fixture (no shebang) from typed statements.
pub fn build_inline_python_fixture(
    identity: &str,
    evidence_dir: &Path,
    statements: &[PythonStmt],
) -> String {
    let content = render_python_program(identity, evidence_dir, statements)
        .unwrap_or_else(|error| panic!("inline python fixture rejected: {error}"));
    content
        .strip_prefix("#!/usr/bin/env python3\n")
        .unwrap_or(&content)
        .to_string()
}

/// Write a Python fixture wrapping a committed source file with the D11
/// record-and-exit discipline.
pub fn write_committed_python_fixture(
    path: &Path,
    identity: &str,
    evidence_dir: &Path,
    source: &Path,
) -> PathBuf {
    write_python_fixture(
        path,
        identity,
        evidence_dir,
        &[PythonStmt::ExecCommitted {
            source: source.to_path_buf(),
        }],
    )
}

/// Read attempt records sorted by atomically allocated ordinal.
pub fn attempt_records(evidence_dir: &Path) -> Result<Vec<String>, String> {
    let base = evidence_dir.join("fixture-attempts.d");
    if !base.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for entry in
        fs::read_dir(&base).map_err(|error| format!("read attempts {}: {error}", base.display()))?
    {
        let entry = entry.map_err(|error| format!("attempt dir entry: {error}"))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "non-UTF-8 attempt ordinal".to_string())?;
        let ordinal = name
            .parse::<u64>()
            .map_err(|_| format!("invalid attempt ordinal directory: {name}"))?;
        entries.push((ordinal, entry.path()));
    }
    entries.sort_by_key(|(ordinal, _)| *ordinal);
    let mut records = Vec::new();
    for (ordinal, dir) in entries {
        let record = dir.join("record");
        let text = fs::read_to_string(&record)
            .map_err(|error| format!("read attempt record {}: {error}", record.display()))?;
        let line = text
            .strip_suffix('\n')
            .ok_or_else(|| format!("attempt record {ordinal} lacks newline"))?;
        if line.contains('\n') {
            return Err(format!("attempt record {ordinal} has extra lines"));
        }
        records.push(line.to_string());
    }
    Ok(records)
}

// ---------------------------------------------------------------------------
// Harness-created executable registry
// ---------------------------------------------------------------------------

fn registered_executables() -> &'static Mutex<HashSet<PathBuf>> {
    static SET: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

pub(crate) fn is_registered_executable(path: &Path) -> bool {
    let set = registered_executables()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if set.contains(path) {
        return true;
    }
    if let Ok(canonical) = fs::canonicalize(path)
        && set.contains(&canonical)
    {
        return true;
    }
    false
}

#[doc(hidden)]
pub(crate) fn write_executable_content(path: &Path, content: &str) -> PathBuf {
    fs::write(path, content)
        .unwrap_or_else(|error| panic!("script write failed for {}: {error}", path.display()));
    #[cfg(unix)]
    {
        let mut permissions = fs::metadata(path)
            .unwrap_or_else(|error| {
                panic!("script metadata failed for {}: {error}", path.display())
            })
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions)
            .unwrap_or_else(|error| panic!("script chmod failed for {}: {error}", path.display()));
    }
    let read_back = fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("script read-back failed for {}: {error}", path.display()));
    assert_eq!(
        read_back,
        content,
        "script content verification failed for {}",
        path.display()
    );
    let mut set = registered_executables()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    set.insert(path.to_path_buf());
    if let Ok(canonical) = fs::canonicalize(path) {
        set.insert(canonical);
    }
    path.to_path_buf()
}

// ---------------------------------------------------------------------------
// Fixture root ownership and plans
// ---------------------------------------------------------------------------

fn root_state() -> &'static Mutex<Option<OwnedFixtureDir>> {
    static STATE: OnceLock<Mutex<Option<OwnedFixtureDir>>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(None))
}

fn claim_fixture_root() -> OwnedFixtureDir {
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the epoch")
        .as_nanos();
    fixture::claim_unique("sh", |attempt| {
        std::env::temp_dir().join(format!("karpal-verify-sh-{pid}-{nanos}-{attempt}"))
    })
}

fn ensure_fixture_root() -> PathBuf {
    let mut state = root_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if state.is_none() {
        *state = Some(claim_fixture_root());
    }
    state
        .as_ref()
        .expect("fixture root should have been claimed")
        .path()
        .to_path_buf()
}

/// Serialize fixture use in one test process.
pub struct DataDir {
    _guard: MutexGuard<'static, ()>,
}

impl Drop for DataDir {
    fn drop(&mut self) {
        cleanup();
    }
}

/// Acquire the fixture lock; the returned guard runs cleanup on drop.
pub fn acquire() -> DataDir {
    static LOCK: Mutex<()> = Mutex::new(());
    DataDir {
        _guard: LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()),
    }
}

/// Release the currently claimed fixture directory, if any.
pub fn cleanup() {
    let taken = {
        let mut state = root_state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.take()
    };
    drop(taken);
}

/// Allocate a unique path under the currently claimed fixture root.
pub fn fixture_tool_path(prefix: &str) -> PathBuf {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after the epoch")
        .as_nanos();
    ensure_fixture_root().join(format!("{prefix}_{}_{id}_{nanos}.sh", std::process::id()))
}

pub fn plan_on(kind: CommandKind, tool: &Path) -> InvocationPlan {
    InvocationPlan {
        kind,
        executable: "/bin/sh".to_string(),
        args: vec![
            tool.to_str()
                .expect("sh fixture path must be UTF-8")
                .to_string(),
        ],
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
    }
}

/// Invocation plan that executes the tool itself (useful for probes).
pub fn direct_plan(kind: CommandKind, tool: &Path) -> InvocationPlan {
    InvocationPlan {
        kind,
        executable: tool
            .to_str()
            .expect("sh fixture path must be UTF-8")
            .to_string(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
    }
}
