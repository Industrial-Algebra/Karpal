// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! D11/D16 typed Python fixture wrapper and committed-source execution.

use std::path::{Path, PathBuf};

use super::{FIXTURE_FAILURE_EXIT, PYTHON_FIXTURE_MIN_INTENDED_EXIT, check_evidence_dir};

/// D11: first-line record prefix every Python fixture writes.
pub const PYTHON_FIXTURE_FIRST_LINE_RECORD: &str = "karpal-fixture-record: python-fixture-v2";

/// D11: prefix of per-invocation Python record files in the evidence directory.
pub const PYTHON_FIXTURE_RECORD_PREFIX: &str = "python-record-";

/// Typed Python fixture statement.
#[derive(Clone, Debug)]
pub enum PythonStmt {
    Write(String),
    Print(String),
    Exit(i32),
    RaiseSystemExit(i32),
    RaiseValueError,
    Attempt(String),
    /// Execute a committed Python source file as `__main__` in this wrapper.
    ExecCommitted {
        source: PathBuf,
    },
    IfArgEquals {
        index: usize,
        value: String,
        then_body: Vec<PythonStmt>,
        else_body: Vec<PythonStmt>,
    },
}

fn python_literal(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || (c as u32) == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn python_validate_code(code: i32) -> Result<i32, String> {
    if code == 0 {
        return Ok(0);
    }
    if code == FIXTURE_FAILURE_EXIT {
        return Err("python intended exit 97 is reserved".into());
    }
    if !(PYTHON_FIXTURE_MIN_INTENDED_EXIT..=255).contains(&code) {
        return Err(format!(
            "python intended exit code must be 3..=255 except 97, got {code}"
        ));
    }
    Ok(code)
}

fn python_indent(depth: usize) -> String {
    "    ".repeat(depth)
}

/// Validate that a committed source is one of the repository's committed
/// Python fixtures under `tests/fixtures/python/` (no symlink, regular file).
fn validate_committed_source(source: &Path) -> Result<String, String> {
    if !source.is_absolute() {
        return Err(format!(
            "committed python source must be absolute: {}",
            source.display()
        ));
    }
    let path = source
        .to_str()
        .ok_or_else(|| "committed python source path is not UTF-8".to_string())?;
    if path.contains('\0') || path.contains('\n') || path.contains('\r') {
        return Err("committed python source path contains unsafe byte".into());
    }
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("python");
    let canonical_dir = std::fs::canonicalize(&fixtures_dir)
        .map_err(|error| format!("committed fixtures dir unreadable: {error}"))?;
    let metadata = std::fs::symlink_metadata(source)
        .map_err(|error| format!("committed python source unreadable: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err("committed python source must be a regular non-symlink file".into());
    }
    let canonical_source = std::fs::canonicalize(source)
        .map_err(|error| format!("committed python source canonicalize: {error}"))?;
    if canonical_source.parent() != Some(canonical_dir.as_path()) {
        return Err(format!(
            "committed python source is not in tests/fixtures/python: {}",
            source.display()
        ));
    }
    if canonical_source.extension().and_then(|e| e.to_str()) != Some("py") {
        return Err("committed python source must have .py extension".into());
    }
    Ok(path.to_string())
}

fn render_python_stmts(
    statements: &[PythonStmt],
    depth: usize,
    out: &mut String,
) -> Result<(), String> {
    let ind = python_indent(depth);
    for statement in statements {
        match statement {
            PythonStmt::Write(text) => {
                out.push_str(&format!(
                    "{ind}_fx_sys.stdout.write({})\n",
                    python_literal(text)
                ));
            }
            PythonStmt::Print(text) => {
                out.push_str(&format!(
                    "{ind}_fx_sys.stdout.write({})\n",
                    python_literal(&format!("{text}\n"))
                ));
            }
            PythonStmt::Exit(code) => {
                let code = python_validate_code(*code)?;
                out.push_str(&format!("{ind}_fx_sys.exit({code})\n"));
            }
            PythonStmt::RaiseSystemExit(code) => {
                let code = python_validate_code(*code)?;
                out.push_str(&format!("{ind}raise SystemExit({code})\n"));
            }
            PythonStmt::RaiseValueError => {
                out.push_str(&format!("{ind}raise ValueError(\"fixture-error\")\n"));
            }
            PythonStmt::Attempt(label) => {
                if label.contains('\0') || label.contains('\n') || label.contains('\r') {
                    return Err("python attempt label must be one line".into());
                }
                out.push_str(&format!("{ind}_fx_attempt({})\n", python_literal(label)));
            }
            PythonStmt::ExecCommitted { source } => {
                let path = validate_committed_source(source)?;
                out.push_str(&format!(
                    "{ind}_fx_exec_committed({})\n",
                    python_literal(&path)
                ));
            }
            PythonStmt::IfArgEquals {
                index,
                value,
                then_body,
                else_body,
            } => {
                if *index == 0 {
                    return Err("python argument index starts at 1".into());
                }
                out.push_str(&format!(
                    "{ind}if len(_fx_sys.argv) > {index} and _fx_sys.argv[{index}] == {}:\n",
                    python_literal(value)
                ));
                if then_body.is_empty() {
                    out.push_str(&format!("{ind}    pass\n"));
                } else {
                    render_python_stmts(then_body, depth + 1, out)?;
                }
                out.push_str(&format!("{ind}else:\n"));
                if else_body.is_empty() {
                    out.push_str(&format!("{ind}    pass\n"));
                } else {
                    render_python_stmts(else_body, depth + 1, out)?;
                }
            }
        }
    }
    Ok(())
}

pub fn render_python(
    identity: &str,
    evidence_dir: &Path,
    statements: &[PythonStmt],
) -> Result<String, String> {
    check_evidence_dir(evidence_dir)?;
    let id = python_literal(identity);
    let dir = python_literal(
        evidence_dir
            .to_str()
            .ok_or_else(|| "evidence dir is not UTF-8".to_string())?,
    );
    let mut out = String::new();
    out.push_str("#!/usr/bin/env python3\n");
    out.push_str("# karpal-fixture-discipline: python fixture v5\n");
    out.push_str(&format!(
        r#"import sys as _fx_sys
_fx_sys.dont_write_bytecode = True
import os as _fx_os
import time as _fx_time
_fx_identity = {id}
_fx_dir = {dir}
if not _fx_os.path.isabs(_fx_dir) or not _fx_os.path.isdir(_fx_dir):
    _fx_os._exit(97)
def _fx_failure_line(message):
    return "fixture-failure: %s: %s\n" % (_fx_identity, message)
def _fx_fail(message):
    line = _fx_failure_line(message)
    try:
        with open(_fx_os.path.join(_fx_dir, "fixture-failures.log"), "a", encoding="utf-8") as handle:
            handle.write(line)
            handle.flush()
    except Exception:
        pass
    try:
        _fx_sys.stderr.write(line)
        _fx_sys.stderr.flush()
    except Exception:
        pass
    _fx_os._exit(97)
_fx_nonce = "%d-%d" % (_fx_os.getpid(), _fx_time.time_ns())
_fx_record_path = None
for _fx_try in range(100):
    _fx_candidate = _fx_os.path.join(
        _fx_dir,
        "python-record-%d-%d" % (_fx_os.getpid(), _fx_time.time_ns() + _fx_try),
    )
    try:
        _fx_fd = _fx_os.open(_fx_candidate, _fx_os.O_CREAT | _fx_os.O_EXCL | _fx_os.O_WRONLY, 0o600)
        _fx_os.close(_fx_fd)
        _fx_record_path = _fx_candidate
        break
    except FileExistsError:
        continue
    except Exception as _fx_e:
        _fx_fail("python record path allocation failed: %s" % _fx_e)
if _fx_record_path is None:
    _fx_fail("python record path allocation failed")
_fx_first = "karpal-fixture-record: python-fixture-v2 identity=%s invocation=%s\n" % (_fx_identity, _fx_nonce)
try:
    with open(_fx_record_path, "a", encoding="utf-8") as _fx_f:
        _fx_f.write(_fx_first)
        _fx_f.flush()
    with open(_fx_record_path, "rb") as _fx_f:
        _fx_bytes = _fx_f.read()
except Exception as _fx_e:
    _fx_fail("python record write failed: %s" % _fx_e)
if _fx_bytes != _fx_first.encode("utf-8"):
    _fx_fail("python record read-back mismatch")
def _fx_flush_streams():
    try:
        _fx_sys.stdout.flush()
    except Exception as _fx_e:
        _fx_fail("python stdout flush failed: %s" % _fx_e)
    try:
        _fx_sys.stderr.flush()
    except Exception as _fx_e:
        _fx_fail("python stderr flush failed: %s" % _fx_e)
def _fx_write_status(code):
    _fx_flush_streams()
    status_line = "status=%d\n" % code
    try:
        with open(_fx_record_path, "a", encoding="utf-8") as _fx_f:
            _fx_f.write(status_line)
            _fx_f.flush()
        with open(_fx_record_path, "rb") as _fx_f:
            _fx_data = _fx_f.read()
    except Exception as _fx_e:
        _fx_fail("python status record failed: %s" % _fx_e)
    if _fx_data != (_fx_first + status_line).encode("utf-8"):
        _fx_fail("python status append verification failed")
def _fx_attempt(label):
    base = _fx_os.path.join(_fx_dir, "fixture-attempts.d")
    try:
        _fx_os.makedirs(base, exist_ok=True)
    except Exception as _fx_e:
        _fx_fail("attempt directory failed: %s" % _fx_e)
    n = 1
    while True:
        path = _fx_os.path.join(base, str(n))
        try:
            _fx_os.mkdir(path)
            break
        except FileExistsError:
            n += 1
            if n > 100000:
                _fx_fail("attempt ordinal exhausted")
        except Exception as _fx_e:
            _fx_fail("attempt ordinal allocation failed: %s" % _fx_e)
    line = "attempt: %s ordinal=%d label=%s\n" % (_fx_identity, n, label)
    rec = _fx_os.path.join(path, "record")
    try:
        with open(rec, "x", encoding="utf-8") as _fx_f:
            _fx_f.write(line)
            _fx_f.flush()
        with open(rec, "r", encoding="utf-8", newline="") as _fx_f:
            data = _fx_f.read()
        with open(rec, "rb") as _fx_f:
            raw = _fx_f.read()
    except Exception as _fx_e:
        _fx_fail("attempt write failed: %s" % _fx_e)
    if data != line or len(raw) != len(line.encode("utf-8")):
        _fx_fail("attempt read-back mismatch")
def _fx_validate_code(code):
    if code is None:
        return 0
    if isinstance(code, bool) or not isinstance(code, int):
        _fx_fail("python non-integer SystemExit: %r" % (code,))
    if code == 0:
        return 0
    if code == 97 or code < 3 or code > 255:
        _fx_fail("python reserved or out-of-range exit code: %d" % code)
    return code
def _fx_exec_committed(path):
    try:
        with open(path, "r", encoding="utf-8") as _fx_h:
            _fx_source = _fx_h.read()
        _fx_code = compile(_fx_source, path, "exec")
        _fx_globals = globals()
        _fx_globals["__name__"] = "__main__"
        _fx_globals["__file__"] = path
        exec(_fx_code, _fx_globals)
    except SystemExit:
        raise
    except BaseException as _fx_e:
        _fx_fail("committed source failed: %s: %s" % (type(_fx_e).__name__, _fx_e))
def _fx_main():
"#,
        id = id,
        dir = dir,
    ));
    if statements.is_empty() {
        out.push_str("    pass\n");
    } else {
        render_python_stmts(statements, 1, &mut out)?;
    }
    out.push_str(
        r#"try:
    _fx_main()
except SystemExit as _fx_exc:
    _fx_code = _fx_validate_code(_fx_exc.code)
    _fx_write_status(_fx_code)
    _fx_sys.exit(_fx_code)
except BaseException as _fx_exc:
    _fx_fail("python operational exception: %s: %s" % (type(_fx_exc).__name__, _fx_exc))
else:
    _fx_write_status(0)
"#,
    );
    Ok(out)
}
