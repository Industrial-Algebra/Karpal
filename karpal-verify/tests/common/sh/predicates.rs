// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Typed predicate emitters (script control-flow decisions only). Predicate
//! errors fail the fixture and never collapse into false.

use super::language::{Predicate, Renderer, fn_suffix, validate_plain_filename};
use super::shell_quote;

impl Renderer<'_> {
    pub(super) fn render_predicate(
        &mut self,
        predicate: &Predicate,
        site: &str,
        name_suffix: &str,
    ) -> Result<String, String> {
        let fn_name = format!("u41_pred_{}_{}", fn_suffix(site), name_suffix);
        let mut body = String::new();
        let pred_stem = format!("{}_{}", fn_suffix(site), name_suffix);
        let st = format!("_u41_st_{pred_stem}");
        match predicate {
            Predicate::Not(inner) => {
                let inner_name =
                    self.render_predicate(inner, site, &format!("{name_suffix}_inner"))?;
                let st_inner = format!("_u41_st_{pred_stem}");
                self.line(&mut body, &format!("{st_inner}=0"), site, "predicate");
                self.line(
                    &mut body,
                    &format!("{inner_name} \"$@\" || {st_inner}=$?"),
                    site,
                    "predicate-not",
                );
                body.push_str(&format!(
                    "case \"${{{st_inner}}}\" in\n  0) return 1 ;;\n  1) return 0 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("predicate error status "),
                        Self::runtime_part(&st_inner),
                    ])
                ));
            }
            Predicate::FileExists(path) => {
                let p = self.owned_path(path, "predicate")?;
                let p_q = shell_quote(&p);
                self.line(
                    &mut body,
                    &format!("{st}=0; [ -e {p_q} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("file-exists predicate failed with status "),
                        Self::runtime_part(&st),
                    ])
                ));
            }
            Predicate::RegularFile(path) => {
                let p = self.owned_path(path, "predicate")?;
                let p_q = shell_quote(&p);
                self.line(
                    &mut body,
                    &format!("{st}=0; [ -f {p_q} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("regular-file predicate failed with status "),
                        Self::runtime_part(&st),
                    ])
                ));
            }
            Predicate::NonEmpty(path) => {
                let p = self.owned_path(path, "predicate")?;
                let p_q = shell_quote(&p);
                self.line(
                    &mut body,
                    &format!("{st}=0; [ -f {p_q} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                let call = Self::fx_call(&[
                    Self::text_part("expected file is not a regular file: "),
                    shell_quote(&p),
                    Self::text_part(" status "),
                    Self::runtime_part(&st),
                ]);
                body.push_str(&format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi\n"));
                self.line(
                    &mut body,
                    &format!("u41_read_count {p_q}"),
                    site,
                    "predicate-count",
                );
                self.line(
                    &mut body,
                    "if u41_uint_gt \"$U41_COUNT\" 0; then return 0; else return 1; fi",
                    site,
                    "predicate-compare",
                );
            }
            Predicate::FileByteCount { path, count } => {
                let p = self.owned_path(path, "predicate")?;
                let p_q = shell_quote(&p);
                self.line(
                    &mut body,
                    &format!("{st}=0; [ -f {p_q} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                let call = Self::fx_call(&[
                    Self::text_part("expected file is not a regular file: "),
                    shell_quote(&p),
                    Self::text_part(" status "),
                    Self::runtime_part(&st),
                ]);
                body.push_str(&format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi\n"));
                self.line(
                    &mut body,
                    &format!("u41_read_count {p_q}"),
                    site,
                    "predicate-count",
                );
                self.line(
                    &mut body,
                    &format!(
                        "if u41_uint_eq \"$U41_COUNT\" {count}; then return 0; else return 1; fi"
                    ),
                    site,
                    "predicate-compare",
                );
            }
            Predicate::Equal(left, right) => {
                let lhs = left.render()?;
                let rhs = right.render()?;
                self.line(
                    &mut body,
                    &format!("{st}=0; [ {lhs} = {rhs} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("equality predicate failed with status "),
                        Self::runtime_part(&st),
                    ])
                ));
            }
            Predicate::ArgEquals { index, value } => {
                if *index == 0 {
                    return Err("argument index starts at 1".into());
                }
                if value.contains('\0') {
                    return Err("argument value contains NUL".into());
                }
                let v_q = shell_quote(value);
                self.line(
                    &mut body,
                    &format!("{st}=0; [ \"${{{index}-}}\" = {v_q} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("argument predicate failed with status "),
                        Self::runtime_part(&st),
                    ])
                ));
            }
            Predicate::ArgCount(count) => {
                self.line(
                    &mut body,
                    &format!("{st}=0; [ \"$#\" = {count} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("argument-count predicate failed with status "),
                        Self::runtime_part(&st),
                    ])
                ));
            }
            Predicate::PatternMatchesFile { pattern, path } => {
                if pattern.contains('\0') || pattern.contains('\n') || pattern.contains('\r') {
                    return Err("pattern contains NUL/newline".into());
                }
                let p = self.owned_path(path, "predicate")?;
                let p_q = shell_quote(&p);
                let pattern_q = shell_quote(pattern);
                self.line(
                    &mut body,
                    &format!("{st}=0; [ -f {p_q} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                let call = Self::fx_call(&[
                    Self::text_part("expected file is not a regular file: "),
                    shell_quote(&p),
                    Self::text_part(" status "),
                    Self::runtime_part(&st),
                ]);
                body.push_str(&format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi\n"));
                self.line(
                    &mut body,
                    &format!("u41_read_count {p_q}"),
                    site,
                    "predicate-count",
                );
                let empty_call =
                    Self::fx_call(&[Self::text_part("expected file is empty: "), shell_quote(&p)]);
                body.push_str(&format!(
                    "if u41_uint_eq \"$U41_COUNT\" 0; then {empty_call}; fi\n"
                ));
                self.line(
                    &mut body,
                    &format!("{st}=0; grep -q -- {pattern_q} {p_q} || {st}=$?"),
                    site,
                    "predicate-grep",
                );
                let grep_call = Self::fx_call(&[
                    Self::text_part("grep failed with status "),
                    Self::runtime_part(&st),
                    Self::text_part(" for "),
                    shell_quote(&p),
                ]);
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {grep_call} ;;\nesac\n"
                ));
            }
            Predicate::VariableNonEmpty(var) => {
                let v = var.shell_name();
                self.line(
                    &mut body,
                    &format!("{st}=0; [ -n \"${{{v}}}\" ] || {st}=$?"),
                    site,
                    "predicate",
                );
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("non-empty predicate failed with status "),
                        Self::runtime_part(&st),
                    ])
                ));
            }
            Predicate::PidLive(value) => {
                let value_s = value.render()?;
                self.line(
                    &mut body,
                    &format!("u41_parse_pid {value_s}"),
                    site,
                    "predicate-pid",
                );
                self.line(
                    &mut body,
                    &format!("{st}=0; kill -0 \"$U41_PID\" 2>/dev/null || {st}=$?"),
                    site,
                    "predicate-kill",
                );
                let call = Self::fx_call(&[
                    Self::text_part("kill -0 invalid invocation status "),
                    Self::runtime_part(&st),
                ]);
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {call} ;;\nesac\n"
                ));
            }
            Predicate::FilesDiffer { before, after } => {
                let b = self.owned_path(before, "predicate")?;
                let a = self.owned_path(after, "predicate")?;
                let b_q = shell_quote(&b);
                let a_q = shell_quote(&a);
                for p in [&b, &a] {
                    let p_q = shell_quote(p);
                    self.line(
                        &mut body,
                        &format!("{st}=0; [ -e {p_q} ] || {st}=$?"),
                        site,
                        "predicate",
                    );
                    let call = Self::fx_call(&[
                        Self::text_part("path does not exist: "),
                        shell_quote(p),
                        Self::text_part(" status "),
                        Self::runtime_part(&st),
                    ]);
                    body.push_str(&format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi\n"));
                }
                self.line(
                    &mut body,
                    &format!("{st}=0; cmp -s {b_q} {a_q} || {st}=$?"),
                    site,
                    "predicate-cmp",
                );
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 1 ;;\n  1) return 0 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("snapshot comparison failed with status "),
                        Self::runtime_part(&st),
                    ])
                ));
            }
            Predicate::WorkingDirectoryEntry { name } => {
                validate_plain_filename(name, "owned-root entry")?;
                let path = self.owned_root.join(name);
                let p = self.owned_path(&path, "predicate")?;
                let p_q = shell_quote(&p);
                self.line(
                    &mut body,
                    &format!("{st}=0; [ -e {p_q} ] || {st}=$?"),
                    site,
                    "predicate",
                );
                body.push_str(&format!(
                    "case \"${{{st}}}\" in\n  0) return 0 ;;\n  1) return 1 ;;\n  *) {} ;;\nesac\n",
                    Self::fx_call(&[
                        Self::text_part("owned-root entry predicate failed with status "),
                        Self::runtime_part(&st),
                    ])
                ));
            }
        }
        self.defs.push(format!("{fn_name}() {{\n{body}}}\n"));
        Ok(fn_name)
    }
}
