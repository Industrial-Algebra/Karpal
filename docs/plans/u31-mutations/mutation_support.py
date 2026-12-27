#!/usr/bin/env python3
"""Path-relative support for corrected historical mutation drivers.

All git operations happen only in fresh disposable clones under a fresh
target/u31-mutations directory, with all repository-local GIT_* environment
removed and the resolved gitdir/worktree verified to be the fresh clone before
any checkout/restore. The governing worktree is never restored or cleaned.
Every run preserves per-control/per-mutant logs and writes fresh
summary.json/summary.txt without overwriting an existing run directory.
"""
from pathlib import Path
import json, os, re, subprocess, sys, tempfile, time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
TOOLCHAIN = "nightly-2026-12-11"
HISTORICAL_REV = "ad9b993f69d783e2849f32290c2e121f291ae63c"

class AnchorMiss(Exception):
    pass

def _text(value):
    if value is None:
        return ""
    if isinstance(value, bytes):
        return value.decode("utf-8", "replace")
    return str(value)

def make_out_dir(label):
    parent = REPO / "target" / "u31-mutations"
    parent.mkdir(parents=True, exist_ok=True)
    d = Path(tempfile.mkdtemp(prefix=f"{label}-", dir=parent))
    if not d.is_dir() or any(d.iterdir()):
        raise SystemExit(f"fresh output directory was not empty: {d}")
    return d

def run(argv, cwd=None, env=None, timeout=1800):
    t = time.time()
    try:
        p = subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout + p.stderr, time.time() - t
    except subprocess.TimeoutExpired as e:
        out = _text(e.stdout) + _text(e.stderr)
        return "timeout", out, time.time() - t

def git_clean_env():
    """Remove every repo-local GIT_* override before any git invocation."""
    return {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}

def git_run(argv, cwd=None, timeout=120):
    return run(argv, cwd=cwd, env=git_clean_env(), timeout=timeout)

def clone_source():
    """Resolve a clonable git directory without touching the governing tree."""
    dotgit = REPO / ".git"
    if dotgit.is_file():
        text = dotgit.read_text().strip()
        if text.startswith("gitdir:"):
            gd = Path(text.split(":", 1)[1].strip())
            if not gd.is_absolute():
                gd = (REPO / gd).resolve()
            if gd.parent.name == "worktrees":
                return gd.parents[1].parent
            return gd.parent
        return REPO
    return REPO

def verify_git_identity(clone):
    """Require --git-dir and --show-toplevel to resolve to the fresh clone."""
    rc, log, _ = git_run([
        "git", "-C", str(clone), "rev-parse", "--path-format=absolute",
        "--git-dir", "--show-toplevel",
    ])
    if rc != 0:
        raise SystemExit(f"cannot resolve clone git identity: {log[-500:]}")
    parts = [p.strip() for p in log.splitlines() if p.strip()]
    if len(parts) != 2:
        raise SystemExit(f"unexpected git identity output: {log!r}")
    gitdir = Path(parts[0]).resolve()
    toplevel = Path(parts[1]).resolve()
    want_gitdir = (clone / ".git").resolve()
    want_top = clone.resolve()
    if gitdir != want_gitdir or toplevel != want_top:
        raise SystemExit(
            f"git identity escaped fresh clone: gitdir={gitdir} (want {want_gitdir}), "
            f"top={toplevel} (want {want_top})"
        )

def verify_revision(clone, rev):
    rc, log, _ = git_run(["git", "-C", str(clone), "rev-parse", "HEAD"])
    got = log.strip()
    if rc != 0 or got != rev:
        raise SystemExit(f"bad revision identity: got {got!r}, expected {rev}")

def fresh_clone(out, rev):
    clone = out / "repo"
    rc, log, _ = git_run([
        "git", "clone", "-q", "--local", "--no-hardlinks",
        str(clone_source()), str(clone),
    ])
    if rc != 0:
        raise SystemExit(f"clone failed rc={rc}: {log[-500:]}")
    verify_git_identity(clone)
    for r in (HISTORICAL_REV, rev):
        if git_run(["git", "-C", str(clone), "cat-file", "-e", r + "^{commit}"])[0] != 0:
            rc, log, _ = git_run(["git", "-C", str(clone), "fetch", "-q", str(clone_source()), r])
            if rc != 0:
                raise SystemExit(f"fetch {r} failed: {log[-500:]}")
    verify_git_identity(clone)
    rc, log, _ = git_run(["git", "-C", str(clone), "checkout", "-q", "--detach", rev])
    if rc != 0:
        raise SystemExit(f"checkout {rev} failed rc={rc}: {log[-500:]}")
    verify_git_identity(clone)
    verify_revision(clone, rev)
    return clone

def restore(clone, rev):
    verify_git_identity(clone)
    rc, log, _ = git_run(["git", "-C", str(clone), "checkout", "--", "."])
    if rc != 0:
        raise SystemExit(f"restore checkout failed: {log[-500:]}")
    rc, log, _ = git_run(["git", "-C", str(clone), "clean", "-fdq"])
    if rc != 0:
        raise SystemExit(f"restore clean failed: {log[-500:]}")
    verify_git_identity(clone)
    verify_revision(clone, rev)
    rc, log, _ = git_run(["git", "-C", str(clone), "status", "--porcelain"])
    if rc != 0 or log.strip():
        raise SystemExit(f"failed restoration (dirty tree): {log[:500]}")

def cargo_env(out):
    env = dict(os.environ)
    env["RUSTUP_TOOLCHAIN"] = TOOLCHAIN
    env["CARGO_TARGET_DIR"] = str(out / "target")
    return env

TEST_RESULT_RE = re.compile(r"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored")

def parse_test_counts(log):
    matches = TEST_RESULT_RE.findall(log or "")
    running = [int(x) for x in re.findall(r"running (\d+) tests?", log or "")]
    invalid_summary = any(
        (status == "ok" and int(failed) != 0)
        or (status == "FAILED" and int(failed) == 0)
        for status, _passed, failed, _ignored in matches
    )
    return {
        "result_lines": len(matches),
        "passed": sum(int(m[1]) for m in matches),
        "failed": sum(int(m[2]) for m in matches),
        "ignored": sum(int(m[3]) for m in matches),
        "failed_result": any(m[0] == "FAILED" for m in matches),
        "any_ok": any(m[0] == "ok" for m in matches),
        "invalid_summary": invalid_summary,
        "running": running,
    }

def cargo_groups(clone, out, groups):
    env = cargo_env(out)
    combined = ""
    dt = 0.0
    args_used = []
    records = []
    for g in groups:
        args = ["cargo", "test", "-q", *g]
        args_used.append(args)
        rc, log, secs = run(args, cwd=clone, env=env, timeout=1800)
        combined += f"\n$ {' '.join(args)}\n{log}"
        dt += secs
        records.append({"args": args, "rc": rc, "log": log, "seconds": secs,
                        "stats": parse_test_counts(log)})
        if rc != 0:
            return rc, combined, dt, args_used, records
    return 0, combined, dt, args_used, records

def apply_edits(clone, edits):
    for edit in edits:
        kind = edit[0]
        rel = edit[1]
        p = clone / rel
        if kind == "replace":
            _, _, old, new = edit
            s = p.read_text()
            c = s.count(old)
            if c < 1:
                raise AnchorMiss(f"{rel}: anchor not found: {old[:80]!r}")
            p.write_text(s.replace(old, new))
        elif kind == "replace_last":
            _, _, old, new, expected = edit
            s = p.read_text()
            c = s.count(old)
            if c != expected:
                raise AnchorMiss(f"{rel}: expected {expected} anchors, found {c}: {old[:80]!r}")
            idx = s.rfind(old)
            if idx < 0:
                raise AnchorMiss(f"{rel}: last anchor vanished")
            p.write_text(s[:idx] + new + s[idx + len(old):])
        elif kind == "replace_impl":
            _, _, header, new = edit
            s = p.read_text()
            lines = s.split("\n")
            try:
                start = lines.index(header)
            except ValueError:
                raise AnchorMiss(f"{rel}: impl header not found: {header!r}")
            try:
                end = next(i for i in range(start + 1, len(lines)) if lines[i] == "}")
            except StopIteration:
                raise AnchorMiss(f"{rel}: impl closing brace not found: {header!r}")
            body = new.rstrip("\n").split("\n")
            lines[start + 1:end] = body[1:-1]
            p.write_text("\n".join(lines))
        elif kind == "remove_block":
            _, _, block = edit
            s = p.read_text()
            c = s.count(block)
            if c != 1:
                raise AnchorMiss(f"{rel}: expected 1 block anchor, found {c}")
            p.write_text(s.replace(block, "", 1))
        elif kind == "append":
            _, _, text = edit
            s = p.read_text()
            p.write_text(s + text)
        else:
            raise SystemExit(f"unknown edit kind {kind}")

def parse_evidence(out, rc):
    """Classify one mutation run.  Compile failures, named kills and aborts
    are separate; incomplete/contradictory/conflicting evidence is
    INCONCLUSIVE."""
    out = _text(out)
    failed = sorted({l.split(" --- FAILED")[0].strip() for l in out.splitlines() if " --- FAILED" in l})
    failed += sorted({l.split(" ... FAILED")[0].replace("test ", "").strip() for l in out.splitlines() if l.startswith("test ") and l.endswith(" ... FAILED")})
    failed = sorted(set(failed))
    compile_err = [l for l in out.splitlines() if l.startswith("error") and ("could not compile" in l or l.startswith("error["))]
    counts = parse_test_counts(out)
    signal_records = [(int(num), name) for num, name in re.findall(r"signal:\s*(\d+),\s*([A-Z0-9]+)", out)]
    signal_conflict = bool(signal_records) and any(rec != (6, "SIGABRT") for rec in signal_records)
    has_signal6 = bool(signal_records) and not signal_conflict and all(rec == (6, "SIGABRT") for rec in signal_records)
    has_stack = ("has overflowed its stack" in out and "fatal runtime error: stack overflow" in out)
    any_signal_or_stack = bool(signal_records) or "SIGABRT" in out or "overflowed its stack" in out or "stack overflow" in out
    signal = "SIGABRT (signal 6)" if has_signal6 and has_stack else None
    if rc == "timeout":
        return "INCONCLUSIVE", failed, compile_err, None
    if counts["invalid_summary"] or signal_conflict:
        return "INCONCLUSIVE", failed, compile_err, None
    # Conflicting or incomplete abort evidence is inconclusive.
    if (has_signal6 and not has_stack) or (has_stack and not has_signal6):
        return "INCONCLUSIVE", failed, compile_err, None
    if has_signal6 and has_stack:
        if (compile_err or failed or counts["failed_result"] or counts["result_lines"] != 0
                or rc != 101):
            return "INCONCLUSIVE", failed, compile_err, None
        if not any(n > 0 for n in counts["running"]):
            return "INCONCLUSIVE", failed, compile_err, None
        return "KILL(abort)", failed, compile_err, signal
    if compile_err:
        if failed or counts["failed_result"] or any_signal_or_stack:
            return "INCONCLUSIVE", failed, compile_err, None
        if rc == 0 or rc == "timeout":
            return "INCONCLUSIVE", failed, compile_err, None
        return "KILL(compile)", failed, compile_err, None
    if any_signal_or_stack:
        return "INCONCLUSIVE", failed, compile_err, None
    if failed or counts["failed_result"]:
        if (rc != 101 or counts["result_lines"] == 0 or counts["failed"] < 1
                or not counts["failed_result"]):
            return "INCONCLUSIVE", failed, compile_err, None
        if not failed or not any(n > 0 for n in counts["running"]):
            return "INCONCLUSIVE", failed, compile_err, None
        return "KILL", failed, compile_err, None
    if rc == 0:
        if (counts["result_lines"] == 0 or counts["passed"] <= 0
                or counts["failed"] != 0 or counts["failed_result"] or counts["any_ok"] is not True):
            return "INCONCLUSIVE", failed, compile_err, None
        return "SURVIVOR", failed, compile_err, None
    return "INCONCLUSIVE", failed, compile_err, None

def _suite_fail(label, msg):
    print(f"ERROR {msg}", file=sys.stderr)
    print(f"{label} exit=1")
    sys.exit(1)

def run_suite(label, rev, mutants, expected, injected_edit=None, only=None, out_dir=None):
    """Run controls and mutants; expected maps name -> dict(verdict,
    failed_tests=set, abort_signal optional, anchor_occurrences optional)."""
    all_names = [m["name"] for m in mutants]
    if not mutants or len(set(all_names)) != len(all_names):
        _suite_fail(label, "empty or duplicate mutant definitions")
    if only is not None:
        only = set(only)
        unknown = only - set(all_names)
        if not only or unknown:
            _suite_fail(label, f"unknown or empty mutant selection: {sorted(unknown) if unknown else 'empty'}")
    selected = [m for m in mutants if only is None or m["name"] in only]
    if not selected:
        _suite_fail(label, "no mutants selected")
    selected_names = [m["name"] for m in selected]
    missing_expected = [n for n in selected_names if n not in expected]
    if missing_expected:
        _suite_fail(label, f"missing expected classification for {missing_expected}")
    allowed_verdicts = {"KILL", "KILL(abort)", "KILL(compile)", "SURVIVOR", "ANCHOR-MISS"}
    for name in selected_names:
        ev = expected[name].get("verdict")
        if ev not in allowed_verdicts:
            _suite_fail(label, f"unknown expected classification for {name}: {ev!r}")
    if only is not None:
        expected = {k: v for k, v in expected.items() if k in only}
    out = out_dir or make_out_dir(label)
    logs = out / "logs"; logs.mkdir()
    clone = fresh_clone(out, rev)
    if injected_edit:
        apply_edits(clone, [injected_edit])
    groups = []
    for m in selected:
        for g in m["groups"]:
            tg = tuple(g)
            if tg not in [tuple(x) for x in groups]:
                groups.append(g)
    results = {}
    control_results = {}
    for g in groups:
        restore(clone, rev)
        if injected_edit:
            apply_edits(clone, [injected_edit])
        rc, log, dt, _, recs = cargo_groups(clone, out, [g])
        slug = re.sub(r"[^A-Za-z0-9_.-]+", "_", "_".join(g)).strip("_")[:140]
        (logs / f"control-{slug}.log").write_text(f"$ cargo test -q {' '.join(g)}\n{log}\n")
        stats = recs[0]["stats"]
        if rc != 0 or stats["result_lines"] == 0 or stats["passed"] <= 0 or stats["failed"] != 0 or stats["failed_result"] or stats["invalid_summary"]:
            _suite_fail(label, f"bad control for {g}: rc={rc} stats={stats}\n{log[-1000:]}")
        control_results[" ".join(g)] = {"rc": rc, "passed": stats["passed"],
                                         "failed": stats["failed"], "seconds": round(dt, 2)}
    for m in selected:
        restore(clone, rev)
        if injected_edit:
            apply_edits(clone, [injected_edit])
        anchor_occurrences = None
        try:
            apply_edits(clone, m["edits"])
            for e in m["edits"]:
                if e[0] == "replace_last":
                    anchor_occurrences = e[4]
        except AnchorMiss as e:
            (logs / f"{m['name']}.log").write_text(f"ANCHOR-MISS: {e}\n")
            results[m["name"]] = {"verdict": "ANCHOR-MISS", "anchor_error": str(e), "edits": m["edits"]}
            continue
        rc, log, dt, args_used, recs = cargo_groups(clone, out, m["groups"])
        (logs / f"{m['name']}.log").write_text(
            f"# edits: {m['edits']!r}\n# commands: {args_used!r}\n{log}\n")
        verdict, failed, compile_err, signal = parse_evidence(log, rc)
        total_stats = {
            "passed": sum(r["stats"]["passed"] for r in recs),
            "failed": sum(r["stats"]["failed"] for r in recs),
            "result_lines": sum(r["stats"]["result_lines"] for r in recs),
            "failed_result": any(r["stats"]["failed_result"] for r in recs),
            "groups": [{"args": r["args"], "rc": r["rc"], "stats": r["stats"]} for r in recs],
        }
        # Counts must be real: survivors need every executed group to have
        # positive passed tests; named kills need the failing group to have a
        # positive failed count and every earlier group positive passed.
        if verdict == "SURVIVOR":
            if rc != 0 or any(r["rc"] != 0 or r["stats"]["passed"] <= 0 or r["stats"]["failed"] != 0 or r["stats"]["invalid_summary"] for r in recs):
                verdict = "INCONCLUSIVE"
        elif verdict == "KILL":
            if rc != 101 or not recs or recs[-1]["rc"] != 101 or recs[-1]["stats"]["failed"] < 1:
                verdict = "INCONCLUSIVE"
            if any(r["rc"] == 0 and r["stats"]["passed"] <= 0 for r in recs[:-1]):
                verdict = "INCONCLUSIVE"
        rec = {
            "verdict": verdict,
            "rc": rc,
            "seconds": round(dt, 2),
            "failed_tests": failed,
            "compile_errors": compile_err[:3],
            "abort_signal": signal,
            "anchor_occurrences": anchor_occurrences,
            "test_counts": total_stats,
            "edits": m["edits"],
            "groups": m["groups"],
        }
        results[m["name"]] = rec
        print(f"{verdict:14} {m['name']:36} rc={rc} failed={failed} passed={total_stats['passed']} failed_count={total_stats['failed']}", flush=True)
    restore(clone, rev)
    errors = []
    for name, exp in expected.items():
        if name not in results:
            errors.append(f"missing mutant result {name}")
            continue
        got = results[name]
        if got["verdict"] != exp["verdict"]:
            errors.append(f"{name}: verdict {got['verdict']} != {exp['verdict']}")
        if exp["verdict"] == "KILL":
            if got.get("rc") != 101:
                errors.append(f"{name}: named failure rc {got.get('rc')} != 101")
            if set(got["failed_tests"]) != set(exp.get("failed_tests", [])):
                errors.append(f"{name}: failed_tests {got['failed_tests']} != {sorted(exp.get('failed_tests', []))}")
            if not exp.get("failed_tests"):
                errors.append(f"{name}: expected named failures were empty")
        if exp["verdict"] == "KILL(abort)":
            if got.get("rc") != 101:
                errors.append(f"{name}: abort rc {got.get('rc')} != 101")
            if got.get("abort_signal") != exp.get("abort_signal", "SIGABRT (signal 6)"):
                errors.append(f"{name}: abort_signal {got.get('abort_signal')} != {exp.get('abort_signal', 'SIGABRT (signal 6)')}")
        if exp["verdict"] == "SURVIVOR":
            if got.get("rc") != 0 or got.get("test_counts", {}).get("passed", 0) <= 0:
                errors.append(f"{name}: survivor lacks positive executed test count")
        if "anchor_occurrences" in exp and got.get("anchor_occurrences") != exp["anchor_occurrences"]:
            errors.append(f"{name}: anchor_occurrences {got.get('anchor_occurrences')} != {exp['anchor_occurrences']}")
    totals = {
        "named": sum(1 for r in results.values() if r.get("verdict") == "KILL"),
        "aborts": sum(1 for r in results.values() if r.get("verdict") == "KILL(abort)"),
        "compile": sum(1 for r in results.values() if r.get("verdict") == "KILL(compile)"),
        "survivors": sum(1 for r in results.values() if r.get("verdict") == "SURVIVOR"),
        "anchor_misses": sum(1 for r in results.values() if r.get("verdict") == "ANCHOR-MISS"),
        "total": len(results),
    }
    summary = {"unit": label, "revision": rev, "out": str(out), "controls": control_results,
               "mutants": results, "totals": totals, "errors": errors}
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    (out / "summary.txt").write_text(
        f"unit={label} rev={rev} out={out}\n"
        f"TOTALS named={totals['named']} aborts={totals['aborts']} compile={totals['compile']} "
        f"survivors={totals['survivors']} anchor-miss={totals['anchor_misses']} of {totals['total']}\n"
        + "".join(f"ERROR {e}\n" for e in errors)
        + f"{label} exit={0 if not errors else 1}\n"
    )
    print(f"out={out}")
    if errors:
        for e in errors:
            print("ERROR", e, file=sys.stderr)
        print(f"{label} exit=1")
        sys.exit(1)
    print(f"TOTALS: {totals['named']} named / {totals['aborts']} aborts / {totals['compile']} compile / {totals['survivors']} survivors / {totals['anchor_misses']} anchor-miss of {totals['total']}")
    print(f"{label} exit=0")
    return summary
