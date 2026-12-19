#!/usr/bin/env python3
"""Compile the owned/borrowed Term move fixtures in a fresh disposable clone.

Expected:
  * 2453b82d: owned move compiles (exit 0).
  * 4312216c: identical owned move fails with exit exactly 101 and E0509.
  * 4312216c: borrowed-field control compiles and runs (exit 0) and stdout is
    exactly the fixture's three x lines.
All git operations use repo-local-GIT_*-cleaned environment in the fresh clone
under target/u31-mutations and verify the resolved gitdir/worktree is that
clone before checkout. The governing worktree is never modified. No external
provers are used.
"""
from pathlib import Path
import json, os, subprocess, sys, tempfile, time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BASE = "2453b82d0eac9125e8d84b4a8eeaed97ad152477"
HEAD = "4312216c1cf855edad54e21ec7da8353e7b9418e"
TOOLCHAIN = "nightly-2026-12-11"
FIX = HERE / "fixtures"
EXPECTED_BORROWED_STDOUT = ["x", "x", "x"]

def _text(value):
    if value is None:
        return ""
    if isinstance(value, bytes):
        return value.decode("utf-8", "replace")
    return str(value)

def git_clean_env():
    return {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}

def run_capture(args, cwd=None, env=None, timeout=1200):
    t = time.time()
    try:
        p = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout, p.stderr, time.time() - t
    except subprocess.TimeoutExpired as e:
        return "timeout", _text(e.stdout), _text(e.stderr), time.time() - t

def git_run(args, cwd=None):
    return run_capture(args, cwd=cwd, env=git_clean_env(), timeout=120)

def clone_source():
    dotgit = REPO / ".git"
    if dotgit.is_file():
        text = dotgit.read_text().strip()
        if text.startswith("gitdir:"):
            gd = Path(text.split(":", 1)[1].strip())
            if not gd.is_absolute():
                gd = (REPO / gd).resolve()
            return gd.parents[1].parent if gd.parent.name == "worktrees" else gd.parent
    return REPO

def verify_git_identity(clone):
    rc, out, err, _ = git_run([
        "git", "-C", str(clone), "rev-parse", "--path-format=absolute",
        "--git-dir", "--show-toplevel",
    ])
    if rc != 0:
        raise SystemExit(f"cannot resolve clone git identity: {out}{err}")
    parts = [p.strip() for p in (out + err).splitlines() if p.strip()]
    if len(parts) != 2:
        raise SystemExit(f"unexpected git identity output: {parts!r}")
    gitdir = Path(parts[0]).resolve()
    top = Path(parts[1]).resolve()
    if gitdir != (clone / ".git").resolve() or top != clone.resolve():
        raise SystemExit(f"git identity escaped fresh clone: {gitdir} / {top}")

def checkout_verified(clone, rev):
    verify_git_identity(clone)
    rc, out, err, _ = git_run(["git", "-C", str(clone), "checkout", "-q", "--detach", rev])
    if rc != 0:
        raise SystemExit(f"checkout {rev} failed: {out}{err}")
    verify_git_identity(clone)
    rc, out, err, _ = git_run(["git", "-C", str(clone), "rev-parse", "HEAD"])
    if rc != 0 or out.strip() != rev:
        raise SystemExit(f"bad revision identity: {out.strip()} != {rev}")

def validate_term_results(results):
    errs = []
    base = results.get("base_owned", {})
    head = results.get("head_owned", {})
    borrowed = results.get("head_borrowed", {})
    if base.get("rc") != 0:
        errs.append(f"base owned rc={base.get('rc')} expected 0")
    if head.get("rc") != 101:
        errs.append(f"head owned rc={head.get('rc')} expected 101")
    if "E0509" not in head.get("stderr", ""):
        errs.append("head owned stderr missing E0509")
    if borrowed.get("rc") != 0:
        errs.append(f"head borrowed rc={borrowed.get('rc')} expected 0")
    if borrowed.get("stdout_lines") != EXPECTED_BORROWED_STDOUT:
        errs.append(f"head borrowed stdout lines {borrowed.get('stdout_lines')} != {EXPECTED_BORROWED_STDOUT}")
    return errs

def main():
    parent = REPO / "target" / "u31-mutations"
    parent.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="term-move-", dir=parent))
    logs = out / "logs"; logs.mkdir()
    clone = out / "repo"
    source = clone_source()
    rc, out_s, err_s, _ = git_run([
        "git", "clone", "-q", "--local", "--no-hardlinks", str(source), str(clone),
    ])
    if rc != 0:
        raise SystemExit(f"clone failed: {out_s}{err_s}")
    verify_git_identity(clone)
    for rev in (BASE, HEAD):
        if git_run(["git", "-C", str(clone), "cat-file", "-e", rev + "^{commit}"])[0] != 0:
            rc, out_s, err_s, _ = git_run(["git", "-C", str(clone), "fetch", "-q", str(source), rev])
            if rc != 0:
                raise SystemExit(f"missing revision {rev}: {out_s}{err_s}")
    env = dict(os.environ, RUSTUP_TOOLCHAIN=TOOLCHAIN)
    results = {}
    exdir = clone / "karpal-verify" / "examples"
    exdir.mkdir(parents=True, exist_ok=True)
    checkout_verified(clone, BASE)
    env_base = dict(env, CARGO_TARGET_DIR=str(out / "target-base"))
    (exdir / "u31_term_move.rs").write_text((FIX / "term_move.rs").read_text())
    rc, stdout, stderr, dt = run_capture(
        ["cargo", "check", "-p", "karpal-verify", "--example", "u31_term_move"],
        cwd=clone, env=env_base)
    (logs / "base-owned-check.stdout.log").write_text(stdout)
    (logs / "base-owned-check.stderr.log").write_text(stderr + f"\nbase-owned-check exit={rc}\n")
    results["base_owned"] = {"rev": BASE, "rc": rc, "exit_expected": 0,
                             "stdout_lines": stdout.splitlines(), "seconds": round(dt, 2)}
    checkout_verified(clone, HEAD)
    env_head = dict(env, CARGO_TARGET_DIR=str(out / "target-head"))
    (exdir / "u31_term_move.rs").write_text((FIX / "term_move.rs").read_text())
    rc, stdout, stderr, dt = run_capture(
        ["cargo", "check", "-p", "karpal-verify", "--example", "u31_term_move"],
        cwd=clone, env=env_head)
    (logs / "head-owned-check.stdout.log").write_text(stdout)
    (logs / "head-owned-check.stderr.log").write_text(stderr + f"\nhead-owned-check exit={rc}\n")
    results["head_owned"] = {"rev": HEAD, "rc": rc, "exit_expected": 101,
                             "has_E0509_stderr": "E0509" in stderr,
                             "stderr": stderr, "stdout_lines": stdout.splitlines(),
                             "seconds": round(dt, 2)}
    (exdir / "u31_term_borrowed.rs").write_text((FIX / "term_borrowed.rs").read_text())
    rc, stdout, stderr, dt = run_capture(
        ["cargo", "run", "-q", "-p", "karpal-verify", "--example", "u31_term_borrowed"],
        cwd=clone, env=env_head)
    (logs / "head-borrowed-run.stdout.log").write_text(stdout)
    (logs / "head-borrowed-run.stderr.log").write_text(stderr + f"\nhead-borrowed-run exit={rc}\n")
    results["head_borrowed"] = {"rev": HEAD, "rc": rc, "exit_expected": 0,
                                "stdout_lines": stdout.splitlines(), "stderr": stderr,
                                "seconds": round(dt, 2)}
    errs = validate_term_results(results)
    # Keep the full stderr out of summary.json (only diagnostic booleans/lines needed).
    results["head_owned"].pop("stderr", None)
    results["head_borrowed"].pop("stderr", None)
    (out / "summary.json").write_text(json.dumps({"out": str(out), "results": results, "errors": errs}, indent=2) + "\n")
    (out / "summary.txt").write_text(
        f"out={out}\nbase_owned rc={results['base_owned']['rc']}\n"
        f"head_owned rc={results['head_owned']['rc']} E0509_stderr={results['head_owned']['has_E0509_stderr']}\n"
        f"head_borrowed rc={results['head_borrowed']['rc']} stdout_lines={results['head_borrowed']['stdout_lines']}\n"
        + "".join(f"ERROR {e}\n" for e in errs)
        + f"term_move_check.py exit={0 if not errs else 1}\n")
    print((out / "summary.txt").read_text(), end="")
    sys.exit(0 if not errs else 1)

if __name__ == "__main__":
    main()
