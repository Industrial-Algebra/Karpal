// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! D15 lifecycle primitives: the supervised pipe-holding descendant and the
//! PID-preserving sentinel launcher. These are the only statements whose
//! rendered text contains the background operator or `exec`.

use super::language::{
    Renderer, SentinelLauncher, SentinelTarget, fn_suffix, validate_plain_filename,
};
use super::shell_quote;

pub(super) fn render_pipe_holding_descendant(
    renderer: &mut Renderer<'_>,
    hold_ms: u64,
    site: &str,
    buf: &mut String,
) -> Result<(), String> {
    let suffix = fn_suffix(site);
    let secs = format!("{}.{:03}", hold_ms / 1000, hold_ms % 1000);
    let status_path = format!("\"${{FX_EVIDENCE_DIR}}\"'/descendant-status-{suffix}.log'");
    let done_path = format!("\"${{FX_EVIDENCE_DIR}}\"'/descendant-done-{suffix}.log'");
    let st = format!("_u41_st_{suffix}");
    renderer.line(buf, "(", site, "descendant-pipes");
    renderer.line(buf, &format!("  {st}=0"), site, "descendant-pipes");
    renderer.line(
        buf,
        &format!("  sleep {} || {st}=$?", shell_quote(&secs)),
        site,
        "descendant-pipes",
    );
    renderer.line(
        buf,
        &format!("  if [ \"${{{st}}}\" != 0 ]; then"),
        site,
        "descendant-status",
    );
    renderer.line(
        buf,
        &format!("    printf '%s\\n' 97 > {status_path} || :"),
        site,
        "descendant-status",
    );
    let call = Renderer::fx_call(&[Renderer::text_part("pipe-holder child operation failed")]);
    renderer.line(buf, &format!("    {call}"), site, "descendant-status");
    renderer.line(buf, "  fi", site, "descendant-status");
    renderer.line(buf, &format!("  {st}=0"), site, "descendant-status");
    renderer.line(
        buf,
        &format!("  printf '%s\\n' 0 > {status_path} || {st}=$?"),
        site,
        "descendant-status",
    );
    let call = Renderer::fx_call(&[
        Renderer::text_part("pipe-holder status record write failed status "),
        Renderer::runtime_part(&st),
    ]);
    renderer.line(
        buf,
        &format!("  if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
        site,
        "descendant-status",
    );
    renderer.line(buf, &format!("  {st}=0"), site, "descendant-done");
    renderer.line(
        buf,
        &format!("  printf '%s\\n' completed > {done_path} || {st}=$?"),
        site,
        "descendant-done",
    );
    let call = Renderer::fx_call(&[
        Renderer::text_part("pipe-holder completion record write failed status "),
        Renderer::runtime_part(&st),
    ]);
    renderer.line(
        buf,
        &format!("  if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
        site,
        "descendant-done",
    );
    renderer.line(buf, ") &", site, "descendant-pipes");
    Ok(())
}

pub(super) fn render_sentinel_launcher(
    renderer: &mut Renderer<'_>,
    launcher: &SentinelLauncher,
    site: &str,
    buf: &mut String,
) -> Result<(), String> {
    validate_plain_filename(launcher.marker_name(), "sentinel marker name")?;
    validate_plain_filename(launcher.record_name(), "sentinel record name")?;
    if launcher.marker_content().contains('\0') {
        return Err("sentinel marker content must not contain NUL".into());
    }
    let suffix = fn_suffix(site);
    let st = format!("_u41_st_{suffix}");
    let sentinel = format!("_u41_sentinel_{suffix}");
    // Independently quoted literal prefix concatenated with fixed expansions.
    let prefix_literal = shell_quote(&format!("/{}-", launcher.prefix()));
    renderer.line(
        buf,
        &format!("{sentinel}=\"${{FX_EVIDENCE_DIR}}\"{prefix_literal}\"$$\""),
        site,
        "sentinel",
    );
    renderer.line(
        buf,
        &format!("{st}=0; mkdir \"${{{sentinel}}}\" || {st}=$?"),
        site,
        "sentinel-mkdir",
    );
    let call = Renderer::fx_call(&[
        Renderer::text_part("sentinel mkdir failed status "),
        Renderer::runtime_part(&st),
    ]);
    renderer.line(
        buf,
        &format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
        site,
        "sentinel",
    );
    let marker_suffix = shell_quote(&format!("/{}", launcher.marker_name()));
    let marker_expr = format!("\"${{{sentinel}}}\"{marker_suffix}");
    let content_q = shell_quote(launcher.marker_content());
    renderer.line(buf, &format!("{st}=0"), site, "sentinel-marker");
    renderer.line(
        buf,
        &format!("printf '%s' {content_q} > {marker_expr} || {st}=$?"),
        site,
        "sentinel-marker-printf",
    );
    let call = Renderer::fx_call(&[
        Renderer::text_part("sentinel marker write failed status "),
        Renderer::runtime_part(&st),
    ]);
    renderer.line(
        buf,
        &format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
        site,
        "sentinel-marker",
    );
    let record_suffix = shell_quote(&format!("/{}", launcher.record_name()));
    let record_expr = format!("\"${{FX_EVIDENCE_DIR}}\"{record_suffix}");
    renderer.line(buf, &format!("{st}=0"), site, "sentinel-record");
    renderer.line(
        buf,
        &format!("printf '%s\\n' \"${{{sentinel}}}\" > {record_expr} || {st}=$?"),
        site,
        "sentinel-record-printf",
    );
    let call = Renderer::fx_call(&[
        Renderer::text_part("sentinel record write failed status "),
        Renderer::runtime_part(&st),
    ]);
    renderer.line(
        buf,
        &format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
        site,
        "sentinel-record",
    );
    if let Some(pid_record) = launcher.pid_record() {
        let p = renderer.owned_path(pid_record, "sentinel pid record")?;
        let p_q = shell_quote(&p);
        renderer.line(buf, &format!("{st}=0"), site, "sentinel-pid");
        renderer.line(
            buf,
            &format!("printf '%s\\n' \"$$\" > {p_q} || {st}=$?"),
            site,
            "sentinel-printf",
        );
        let call = Renderer::fx_call(&[
            Renderer::text_part("sentinel pid record failed: "),
            shell_quote(&p),
            Renderer::text_part(" status "),
            Renderer::runtime_part(&st),
        ]);
        renderer.line(
            buf,
            &format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
            site,
            "sentinel-pid",
        );
    }
    match launcher.target() {
        SentinelTarget::CurrentTestBinary {
            exact_test,
            nocapture,
        } => {
            if exact_test.is_empty()
                || exact_test.contains('\0')
                || exact_test.contains('\n')
                || exact_test.contains('\r')
            {
                return Err("sentinel test name must be one non-empty line".into());
            }
            let exe = std::env::current_exe()
                .map_err(|error| format!("cannot resolve current test binary: {error}"))?;
            let exe_text = exe
                .to_str()
                .ok_or_else(|| "current test binary path is not UTF-8".to_string())?;
            let exe_q = shell_quote(exe_text);
            let test_q = shell_quote(exact_test);
            renderer.line(
                buf,
                &format!("{st}=0; [ -f {exe_q} ] || {st}=$?"),
                site,
                "sentinel-target",
            );
            let call = Renderer::fx_call(&[
                Renderer::text_part("sentinel exec target unavailable (missing): "),
                shell_quote(exe_text),
                Renderer::text_part(" status "),
                Renderer::runtime_part(&st),
            ]);
            renderer.line(
                buf,
                &format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
                site,
                "sentinel-target",
            );
            renderer.line(
                buf,
                &format!("{st}=0; [ -x {exe_q} ] || {st}=$?"),
                site,
                "sentinel-target",
            );
            let call = Renderer::fx_call(&[
                Renderer::text_part("sentinel exec target unavailable (not executable): "),
                shell_quote(exe_text),
                Renderer::text_part(" status "),
                Renderer::runtime_part(&st),
            ]);
            renderer.line(
                buf,
                &format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
                site,
                "sentinel-target",
            );
            let mut exec_line = format!("exec {exe_q} --exact {test_q}");
            if *nocapture {
                exec_line.push_str(" --nocapture");
            }
            renderer.line(buf, &exec_line, site, "sentinel-exec");
        }
        SentinelTarget::VerifiedFixture(path) => {
            let p = renderer.owned_path(path, "sentinel target")?;
            if !super::is_registered_executable(std::path::Path::new(&p)) {
                return Err(format!(
                    "sentinel target is not a harness-created verified fixture: {p}"
                ));
            }
            let p_q = shell_quote(&p);
            renderer.line(
                buf,
                &format!("{st}=0; [ -f {p_q} ] || {st}=$?"),
                site,
                "sentinel-target",
            );
            let call = Renderer::fx_call(&[
                Renderer::text_part("sentinel exec target unavailable (missing): "),
                shell_quote(&p),
                Renderer::text_part(" status "),
                Renderer::runtime_part(&st),
            ]);
            renderer.line(
                buf,
                &format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
                site,
                "sentinel-target",
            );
            renderer.line(
                buf,
                &format!("{st}=0; [ -x {p_q} ] || {st}=$?"),
                site,
                "sentinel-target",
            );
            let call = Renderer::fx_call(&[
                Renderer::text_part("sentinel exec target unavailable (not executable): "),
                shell_quote(&p),
                Renderer::text_part(" status "),
                Renderer::runtime_part(&st),
            ]);
            renderer.line(
                buf,
                &format!("if [ \"${{{st}}}\" != 0 ]; then {call}; fi"),
                site,
                "sentinel-target",
            );
            renderer.line(
                buf,
                &format!(
                    "u41_check_shebang {p_q} {path_label}",
                    path_label = shell_quote(&p)
                ),
                site,
                "sentinel-target",
            );
            renderer.line(buf, &format!("exec {p_q}"), site, "sentinel-exec");
        }
    }
    Ok(())
}
