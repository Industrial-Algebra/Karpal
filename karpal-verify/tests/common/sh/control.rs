// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Control-flow statement emitters: branches, loops, checked line reads,
//! delimiter completeness, assertions, sleeps and declared exits.

use super::language::{
    Predicate, Renderer, Statement, Variable, contains_terminal, fn_suffix, validate_exit_code,
};
use super::shell_quote;

impl Renderer<'_> {
    pub(super) fn render_if_statement(
        &mut self,
        predicate: &Predicate,
        then_body: &[Statement],
        else_body: &[Statement],
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let pred_fn = self.render_predicate(predicate, site, "p")?;
        let then_fn = self.render_body_function(then_body, site, "t")?;
        let else_fn = self.render_body_function(else_body, site, "e")?;
        self.line(buf, &format!("if {pred_fn} \"$@\"; then"), site, "if");
        self.line(buf, &format!("  {then_fn} \"$@\""), site, "if-then");
        self.line(buf, "else", site, "if");
        self.line(buf, &format!("  {else_fn} \"$@\""), site, "if-else");
        self.line(buf, "fi", site, "if");
        Ok(())
    }

    pub(super) fn render_bounded_loop(
        &mut self,
        condition: &Predicate,
        limit: u32,
        body: &[Statement],
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        if limit == 0 {
            return Err("bounded loop limit must be positive".into());
        }
        let pred_fn = self.render_predicate(condition, site, "p")?;
        let body_fn = self.render_body_function(body, site, "b")?;
        let suffix = fn_suffix(site);
        let counter = format!("_u41_i_{suffix}");
        self.line(buf, &format!("{counter}=0"), site, "loop");
        self.line(buf, &format!("while {pred_fn} \"$@\"; do"), site, "loop");
        self.line(
            buf,
            &format!("  {counter}=$(({counter} + 1))"),
            site,
            "loop",
        );
        let call = Self::fx_call(&[Self::text_part(&format!(
            "bounded loop exceeded limit {limit}"
        ))]);
        self.line(
            buf,
            &format!("  if u41_uint_gt \"${{{counter}}}\" {limit}; then {call}; fi"),
            site,
            "loop-limit",
        );
        self.line(buf, &format!("  {body_fn} \"$@\""), site, "loop-body");
        self.line(buf, "done", site, "loop");
        Ok(())
    }

    pub(super) fn render_endless_loop(
        &mut self,
        body: &[Statement],
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let body_fn = self.render_body_function(body, site, "b")?;
        self.line(buf, "while :; do", site, "endless");
        self.line(buf, &format!("  {body_fn} \"$@\""), site, "endless-body");
        self.line(buf, "done", site, "endless");
        Ok(())
    }

    pub(super) fn render_foreach_line(
        &mut self,
        path: &std::path::Path,
        line_var: &Variable,
        expected_lines: Option<u64>,
        body: &[Statement],
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        if contains_terminal(body) {
            return Err("terminal statement inside ForEachLine body is refused".into());
        }
        let p = self.owned_path(path, "read")?;
        let p_q = shell_quote(&p);
        let suffix = fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        let count = format!("_u41_count_{suffix}");
        let v = line_var.shell_name();
        let body_fn = self.render_body_function(body, site, "b")?;
        let call = Self::fx_call(&[
            Self::text_part("read input is a directory: "),
            shell_quote(&p),
        ]);
        self.line(
            buf,
            &format!("if [ -d {p_q} ]; then {call}; fi"),
            site,
            "foreach-dir",
        );
        self.line(
            buf,
            &format!("{st}=0; [ -f {p_q} ] || {st}=$?"),
            site,
            "foreach-file",
        );
        self.status_check_lines(&st, "not a regular file: ", &p, site, "foreach-file", buf);
        self.line(
            buf,
            &format!("u41_check_no_nul {p_q} 'line input'"),
            site,
            "foreach-nul",
        );
        self.line(buf, &format!("{count}=0"), site, "foreach");
        self.line(buf, "U41_READ_BYTES=0", site, "foreach");
        self.line(buf, "while :; do", site, "foreach");
        self.line(
            buf,
            &format!("  if u41_read_record; then {v}=$U41_READ_LINE; else break; fi"),
            site,
            "foreach-read",
        );
        self.line(buf, &format!("  {count}=$(({count} + 1))"), site, "foreach");
        self.line(buf, &format!("  {body_fn} \"$@\""), site, "foreach-body");
        self.line(buf, &format!("done < {p_q}"), site, "foreach");
        self.line(
            buf,
            &format!("u41_check_consumed {p_q} 'line input'"),
            site,
            "foreach-complete",
        );
        if let Some(expected) = expected_lines {
            let call = Self::fx_call(&[
                Self::text_part("consumed "),
                Self::runtime_part(&count),
                Self::text_part(&format!(" records, expected {expected}: ")),
                shell_quote(&p),
            ]);
            self.line(
                buf,
                &format!("if ! u41_uint_eq \"${{{count}}}\" {expected}; then {call}; fi"),
                site,
                "foreach-count",
            );
        }
        Ok(())
    }

    pub(super) fn render_require_delimiter(
        &mut self,
        path: &std::path::Path,
        delimiter: &str,
        terminal: bool,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        if delimiter.contains('\0') || delimiter.contains('\n') || delimiter.contains('\r') {
            return Err("delimiter must be a single NUL-free line".into());
        }
        let p = self.owned_path(path, "delimiter")?;
        let p_q = shell_quote(&p);
        let delim_q = shell_quote(delimiter);
        let suffix = fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        let found = format!("_u41_found_{suffix}");
        let seen = format!("_u41_seen_{suffix}");
        let line = format!("_u41_line_{suffix}");
        let call = Self::fx_call(&[
            Self::text_part("read input is a directory: "),
            shell_quote(&p),
        ]);
        self.line(
            buf,
            &format!("if [ -d {p_q} ]; then {call}; fi"),
            site,
            "delimiter-dir",
        );
        self.line(
            buf,
            &format!("{st}=0; [ -f {p_q} ] || {st}=$?"),
            site,
            "delimiter-file",
        );
        self.status_check_lines(
            &st,
            "delimiter target is not a regular file: ",
            &p,
            site,
            "delimiter-file",
            buf,
        );
        self.line(
            buf,
            &format!("u41_check_no_nul {p_q} 'delimiter input'"),
            site,
            "delimiter-nul",
        );
        self.line(buf, &format!("{found}=0; {seen}=0"), site, "delimiter");
        self.line(buf, "U41_READ_BYTES=0", site, "delimiter");
        self.line(buf, "while :; do", site, "delimiter");
        self.line(
            buf,
            &format!("  if u41_read_record; then {line}=$U41_READ_LINE; else break; fi"),
            site,
            "delimiter-read",
        );
        if terminal {
            let call = Self::fx_call(&[
                Self::text_part("text after terminal delimiter in "),
                shell_quote(&p),
                Self::text_part(": "),
                Self::runtime_part(&line),
            ]);
            self.line(
                buf,
                &format!("  if [ \"${{{seen}}}\" = 1 ]; then {call}; fi"),
                site,
                "delimiter-terminal",
            );
            self.line(
                buf,
                &format!("  if [ \"${{{line}}}\" = {delim_q} ]; then {found}=1; {seen}=1; fi"),
                site,
                "delimiter-match",
            );
        } else {
            self.line(
                buf,
                &format!("  if [ \"${{{line}}}\" = {delim_q} ]; then {found}=1; fi"),
                site,
                "delimiter-match",
            );
        }
        self.line(buf, &format!("done < {p_q}"), site, "delimiter");
        self.line(
            buf,
            &format!("u41_check_consumed {p_q} 'delimiter input'"),
            site,
            "delimiter-complete",
        );
        let call = Self::fx_call(&[
            Self::text_part("delimiter not found in "),
            shell_quote(&p),
            Self::text_part(": "),
            shell_quote(delimiter),
        ]);
        self.line(
            buf,
            &format!("if [ \"${{{found}}}\" != 1 ]; then {call}; fi"),
            site,
            "delimiter-check",
        );
        Ok(())
    }

    pub(super) fn render_assert(
        &mut self,
        predicate: &Predicate,
        message: &str,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        if message.contains('\0') {
            return Err("assert message contains NUL".into());
        }
        let pred_fn = self.render_predicate(predicate, site, "p")?;
        let suffix = fn_suffix(site);
        let st = format!("_u41_st_{suffix}");
        let msg_q = shell_quote(message);
        self.line(buf, &format!("{st}=0"), site, "assert");
        self.line(
            buf,
            &format!("{pred_fn} \"$@\" || {st}=$?"),
            site,
            "assert-pred",
        );
        self.line(
            buf,
            &format!(
                "case \"${{{st}}}\" in 0) : ;; 1) fx {msg_q} ;; *) {} ;; esac",
                Self::fx_call(&[
                    Self::text_part("assert predicate error status "),
                    Self::runtime_part(&st),
                ])
            ),
            site,
            "assert-check",
        );
        Ok(())
    }

    pub(super) fn render_sleep(
        &mut self,
        millis: u64,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        let secs = format!("{}.{:03}", millis / 1000, millis % 1000);
        let command =
            super::language::CommandInvocation::new(super::language::CommandName::Sleep).lit(secs);
        self.render_run_statement(&command, None, site, buf)
    }

    pub(super) fn render_exit(
        &mut self,
        code: u8,
        site: &str,
        buf: &mut String,
    ) -> Result<(), String> {
        validate_exit_code(code)?;
        self.line(buf, &format!("FX_DECLARED_EXIT={code}"), site, "exit");
        self.line(buf, &format!("exit {code}"), site, "exit");
        Ok(())
    }
}
