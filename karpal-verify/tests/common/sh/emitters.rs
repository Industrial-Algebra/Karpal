// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Evidence and command emitters (D2/D3). Every generated write is status
//! checked only; the test verifies exact bytes in Rust.

use std::path::Path;

use super::language::{CommandInvocation, Renderer, Value, Variable};
use super::shell_quote;

impl Renderer<'_> {
    pub(super) fn status_check_lines(
        &self,
        st: &str,
        prefix: &str,
        subject: &str,
        site: &str,
        kind: &str,
        buf: &mut String,
    ) {
        let cond = format!("u41_uint_eq \"${{{st}}}\" 0");
        let parts = vec![
            Self::text_part(prefix),
            Self::text_part(subject),
            Self::text_part(" status "),
            Self::runtime_part(st),
        ];
        let call = Self::fx_call(&parts);
        self.line(buf, &format!("if ! {cond}; then {call}; fi"), site, kind);
    }

    pub(super) fn render_run_statement(
        &mut self,
        command: &CommandInvocation,
        assign_var: Option<&Variable>,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let capture = assign_var.is_some();
        let words = self.render_command_words(command, capture, site, buf)?;
        let redir = self.render_redirections(command)?;
        let cmdline = if redir.is_empty() {
            words
        } else {
            format!("{words} {redir}")
        };
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        let word = command.name.word();
        match assign_var {
            Some(var) => {
                let v = var.shell_name();
                self.line(buf, &format!("{st}=0"), site, "assign");
                self.line(
                    buf,
                    &format!("{v}=$({cmdline}) || {st}=$?"),
                    site,
                    &format!("assign-{word}"),
                );
                self.status_check_lines(&st, "command failed: ", word, site, "assign-check", buf);
            }
            None => {
                self.line(buf, &format!("{st}=0"), site, "status-init");
                self.line(
                    buf,
                    &format!("{cmdline} || {st}=$?"),
                    site,
                    &format!("run-{word}"),
                );
                self.status_check_lines(&st, "command failed: ", word, site, "run-check", buf);
            }
        }
        Ok(())
    }

    pub(super) fn render_emit(
        &mut self,
        value: &Value,
        newline: bool,
        stderr: bool,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let rendered = value.render()?;
        let format = if newline { "%s\\n" } else { "%s" };
        let redirect = if stderr { " >&2" } else { "" };
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        self.line(buf, &format!("{st}=0"), site, "emit");
        self.line(
            buf,
            &format!(
                "printf {} {rendered}{} || {st}=$?",
                shell_quote(format),
                redirect
            ),
            site,
            "emit-printf",
        );
        self.status_check_lines(
            &st,
            "emit failed: printf status ",
            "",
            site,
            "emit-check",
            buf,
        );
        Ok(())
    }

    pub(super) fn render_checked_write(
        &mut self,
        path: &Path,
        content: &str,
        site: &str,
        kind: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let p = self.owned_path(path, kind)?;
        self.render_checked_write_fixed(&p, content, site, kind, buf)
    }

    pub(super) fn render_checked_write_fixed(
        &mut self,
        p: &str,
        content: &str,
        site: &str,
        kind: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        if content.contains('\0') {
            return Err("write content contains NUL".into());
        }
        let p_q = shell_quote(p);
        let content_q = shell_quote(content);
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        self.line(buf, &format!("{st}=0"), site, kind);
        self.line(
            buf,
            &format!("printf '%s' {content_q} > {p_q} || {st}=$?"),
            site,
            &format!("{kind}-printf"),
        );
        self.status_check_lines(
            &st,
            "write failed: ",
            p,
            site,
            &format!("{kind}-check"),
            buf,
        );
        Ok(())
    }

    pub(super) fn render_full_device_write(
        &mut self,
        content: &str,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        if content.contains('\0') {
            return Err("write content contains NUL".into());
        }
        let content_q = shell_quote(content);
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        self.line(buf, &format!("{st}=0"), site, "write");
        self.line(
            buf,
            &format!("printf '%s' {content_q} > /dev/full || {st}=$?"),
            site,
            "write-printf",
        );
        self.status_check_lines(&st, "write failed: ", "/dev/full", site, "write-check", buf);
        Ok(())
    }

    pub(super) fn render_write_runtime(
        &mut self,
        path: &Path,
        value: &Value,
        newline: bool,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let p = self.owned_path(path, "write runtime")?;
        let p_q = shell_quote(&p);
        let rendered = value.render()?;
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        let fmt = if newline { "%s\\n" } else { "%s" };
        self.line(buf, &format!("{st}=0"), site, "write-runtime");
        self.line(
            buf,
            &format!("printf {} {rendered} > {p_q} || {st}=$?", shell_quote(fmt)),
            site,
            "write-runtime-printf",
        );
        self.status_check_lines(&st, "write failed: ", &p, site, "write-runtime-check", buf);
        Ok(())
    }

    pub(super) fn render_append_line(
        &mut self,
        path: &Path,
        line: &str,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        if line.contains('\0') || line.contains('\n') || line.contains('\r') {
            return Err("append line must be one NUL-free line".into());
        }
        let p = self.owned_path(path, "append")?;
        let p_q = shell_quote(&p);
        let line_q = shell_quote(line);
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        self.line(buf, &format!("{st}=0"), site, "append");
        self.line(
            buf,
            &format!("printf '%s\\n' {line_q} >> {p_q} || {st}=$?"),
            site,
            "append-printf",
        );
        self.status_check_lines(&st, "append failed: ", &p, site, "append-check", buf);
        Ok(())
    }

    pub(super) fn render_record_argv_cwd(
        &mut self,
        path: &Path,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let p = self.owned_path(path, "argv record")?;
        let p_q = shell_quote(&p);
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        self.line(buf, &format!("{st}=0"), site, "argv-record");
        self.line(
            buf,
            &format!("printf '%s\\n' \"$@\" > {p_q} || {st}=$?"),
            site,
            "argv-printf",
        );
        self.status_check_lines(
            &st,
            "argv record write failed: ",
            &p,
            site,
            "argv-check",
            buf,
        );
        self.line(buf, &format!("{st}=0"), site, "argv-record");
        self.line(buf, &format!("pwd >> {p_q} || {st}=$?"), site, "argv-pwd");
        self.status_check_lines(
            &st,
            "argv record pwd append failed: ",
            &p,
            site,
            "argv-check",
            buf,
        );
        Ok(())
    }

    pub(super) fn render_touch_runtime(
        &mut self,
        path: &Value,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let p_q = self.render_value_path_check(path, site, "touch-runtime", buf)?;
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        self.line(buf, &format!("{st}=0"), site, "touch-runtime");
        self.line(
            buf,
            &format!("touch {p_q} || {st}=$?"),
            site,
            "touch-runtime-touch",
        );
        self.status_check_lines(
            &st,
            "touch failed: ",
            "path",
            site,
            "touch-runtime-check",
            buf,
        );
        self.line(
            buf,
            &format!("{st}=0; [ -e {p_q} ] || {st}=$?"),
            site,
            "touch-runtime-check",
        );
        self.status_check_lines(
            &st,
            "runtime touch did not create: ",
            "path",
            site,
            "touch-runtime-check",
            buf,
        );
        Ok(())
    }

    pub(super) fn render_attempt(
        &mut self,
        label: &str,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        if label.contains('\0') || label.contains('\n') || label.contains('\r') {
            return Err("attempt label must be one line".into());
        }
        let label_q = shell_quote(label);
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        let dir = format!("_u41_ad_{suffix}");
        let n = format!("_u41_n_{suffix}");
        let line = format!("_u41_line_{suffix}");
        let rec = format!("_u41_rec_{suffix}");
        self.line(
            buf,
            &format!("{dir}=\"$FX_EVIDENCE_DIR/fixture-attempts.d\""),
            site,
            "attempt",
        );
        self.line(
            buf,
            &format!("{st}=0; mkdir -p \"${{{dir}}}\" || {st}=$?"),
            site,
            "attempt-mkdir",
        );
        self.status_check_lines(
            &st,
            "attempt directory failed: status ",
            "",
            site,
            "attempt-check",
            buf,
        );
        self.line(buf, &format!("{n}=1"), site, "attempt");
        self.line(buf, "while :; do", site, "attempt");
        self.line(
            buf,
            &format!("  {st}=0; mkdir \"${{{dir}}}/${{{n}}}\" 2>/dev/null || {st}=$?"),
            site,
            "attempt-alloc",
        );
        self.line(
            buf,
            &format!("  if [ \"${{{st}}}\" = 0 ]; then break; fi"),
            site,
            "attempt",
        );
        let call = Self::fx_call(&[
            Self::text_part("attempt ordinal allocation failed status "),
            Self::runtime_part(&st),
        ]);
        self.line(
            buf,
            &format!(
                "  if [ \"${{{st}}}\" != 1 ] || [ ! -d \"${{{dir}}}/${{{n}}}\" ]; then {call}; fi"
            ),
            site,
            "attempt-check",
        );
        self.line(buf, &format!("  {n}=$(({n} + 1))"), site, "attempt");
        self.line(
            buf,
            &format!(
                "  if u41_uint_gt \"${{{n}}}\" 100000; then {} ; fi",
                Self::fx_call(&[Self::text_part("attempt ordinal exhausted")])
            ),
            site,
            "attempt-check",
        );
        self.line(buf, "done", site, "attempt");
        // Build the record line from independently quoted fragments.
        self.line(
            buf,
            &format!(
                "{line}=\"attempt: ${{FX_IDENTITY}} ordinal=${{{n}}} label=\"{}",
                label_q
            ),
            site,
            "attempt",
        );
        self.line(
            buf,
            &format!("{rec}=\"${{{dir}}}/${{{n}}}/record\""),
            site,
            "attempt",
        );
        self.line(buf, &format!("{st}=0"), site, "attempt");
        self.line(
            buf,
            &format!("printf '%s\\n' \"${{{line}}}\" > \"${{{rec}}}\" || {st}=$?"),
            site,
            "attempt-printf",
        );
        self.status_check_lines(
            &st,
            "attempt write failed status ",
            "",
            site,
            "attempt-check",
            buf,
        );
        Ok(())
    }

    pub(super) fn render_read_pid(
        &mut self,
        path: &Path,
        var: &Variable,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let p = self.owned_path(path, "pid")?;
        let p_q = shell_quote(&p);
        let suffix = super::language::fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        let line = format!("_u41_line_{suffix}");
        self.line(
            buf,
            &format!("{st}=0; [ -f {p_q} ] || {st}=$?"),
            site,
            "pid-read",
        );
        self.status_check_lines(
            &st,
            "pid witness is not a regular file: ",
            &p,
            site,
            "pid-read",
            buf,
        );
        self.line(
            buf,
            &format!("u41_check_no_nul {p_q} 'pid witness'"),
            site,
            "pid-read",
        );
        self.line(buf, "U41_READ_BYTES=0", site, "pid-read");
        self.line(buf, "{", site, "pid-read");
        self.line(
            buf,
            &format!(
                "  if u41_read_record; then {line}=$U41_READ_LINE; else {} ; fi",
                Self::fx_call(&[Self::text_part("pid witness is empty: "), shell_quote(&p),])
            ),
            site,
            "pid-read",
        );
        let call_extra = Self::fx_call(&[
            Self::text_part("pid witness has extra record: "),
            shell_quote(&p),
        ]);
        self.line(
            buf,
            &format!("  if u41_read_record; then {call_extra}; fi"),
            site,
            "pid-read",
        );
        self.line(buf, &format!("}} < {p_q}"), site, "pid-read");
        self.line(
            buf,
            &format!("u41_check_consumed {p_q} 'pid witness'"),
            site,
            "pid-byte-account",
        );
        let call_digits =
            Self::fx_call(&[Self::text_part("not a decimal integer: "), shell_quote(&p)]);
        self.line(
            buf,
            &format!("case \"${{{line}}}\" in ''|*[!0-9]*) {call_digits} ;; esac"),
            site,
            "pid-read",
        );
        self.line(
            buf,
            &format!("u41_parse_pid \"${{{line}}}\""),
            site,
            "pid-parse",
        );
        self.line(
            buf,
            &format!("{}=$U41_PID", var.shell_name()),
            site,
            "pid-read",
        );
        Ok(())
    }
}
