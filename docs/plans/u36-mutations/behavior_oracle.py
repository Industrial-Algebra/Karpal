#!/usr/bin/env python3
"""Exact parse_smt_status base/final behavior oracle in fresh clones.

Expected mappings:
  * base 2453b82d0eac9125e8d84b4a8eeaed97ad152477:
      "sat\\nunsat" -> Some(Unsat)
      "unsupported" -> None
  * historical U31 map head 4312216c1cf855edad54e21ec7da8353e7b9418e:
      "sat\\nunsat" -> Some(Sat)
      "unsupported" -> Some(Unknown)
  * final code HEAD 1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2:
      "sat\\nunsat" -> Some(Sat)
      "unsupported" -> Some(Unknown)

All git operations are confined to fresh disposable clones under
target/u36-mutations, with repository-local GIT_* environment removed and the
clone gitdir/worktree verified before checkout. The governing worktree is
never modified. No external provers are used.
"""
from pathlib import Path
import argparse, json, os, subprocess, sys, tempfile, time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BASE = "2453b82d0eac9125e8d84b4a8eeaed97ad152477"
MAP_HEAD = "4312216c1cf855edad54e21ec7da8353e7b9418e"
FINAL = "1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2"
TOOLCHAIN = "nightly-2026-12-11"

EXPECTED = {
    BASE: {"multi": "Some(Unsat)", "unsupported": "None"},
    MAP_HEAD: {"multi": "Some(Sat)", "unsupported": "Some(Unknown)"},
    FINAL: {"multi": "Some(Sat)", "unsupported": "Some(Unknown)"},
}
EXPECTED_FUNCTION = "parse_smt_status"
EXPECTED_SIGNATURE = "parse_smt_status(stdout: &str) -> Option<ExecutionStatus>"
EXPECTED_INPUTS = {"multi": "sat\nunsat", "unsupported": "unsupported"}
SIGNATURE_LINE = "pub fn parse_smt_status(stdout: &str) -> Option<ExecutionStatus> {"

EXAMPLE = r'''fn main() {
    for (label, input) in [
        ("multi", "sat\nunsat"),
        ("unsupported", "unsupported"),
    ] {
        println!("{label}:{:?}", karpal_verify::parse_smt_status(input));
    }
}
'''


def git_clean_env():
    return {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}


def run(argv, cwd=None, env=None, timeout=1800):
    start = time.time()
    try:
        p = subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout, p.stderr, time.time() - start
    except subprocess.TimeoutExpired as e:
        return "timeout", str(e.stdout or ""), str(e.stderr or ""), time.time() - start


def git_run(argv, cwd=None):
    return run(argv, cwd=cwd, env=git_clean_env(), timeout=120)


def clone_source():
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


def verify_git_identity(clone):
    rc, out, err, _ = git_run([
        "git", "-C", str(clone), "rev-parse", "--path-format=absolute",
        "--git-dir", "--show-toplevel",
    ])
    if rc != 0:
        raise SystemExit(f"cannot resolve clone git identity: {out[-500:]}{err[-500:]}")
    parts = [p.strip() for p in (out + err).splitlines() if p.strip()]
    if len(parts) != 2:
        raise SystemExit(f"unexpected git identity output: {parts!r}")
    if Path(parts[0]).resolve() != (clone / ".git").resolve() or Path(parts[1]).resolve() != clone.resolve():
        raise SystemExit(f"git identity escaped fresh clone: {parts!r}")


def checkout_verified(clone, rev):
    verify_git_identity(clone)
    rc, out, err, _ = git_run(["git", "-C", str(clone), "checkout", "-q", "--detach", rev])
    if rc != 0:
        raise SystemExit(f"checkout {rev} failed: {out[-500:]}{err[-500:]}")
    verify_git_identity(clone)
    rc, out, _ , _ = git_run(["git", "-C", str(clone), "rev-parse", "HEAD"])
    if rc != 0 or out.strip() != rev:
        raise SystemExit(f"bad revision identity: {out.strip()} != {rev}")


def parse_mapping(stdout):
    got = {}
    for line in stdout.splitlines():
        if ":" in line:
            label, value = line.split(":", 1)
            got[label.strip()] = value.strip()
    return got


def validate_results(results):
    errors = []
    for rev, expected in EXPECTED.items():
        got = results.get(rev)
        if got is None:
            errors.append(f"missing result for {rev}")
        elif set(got.keys()) != set(expected.keys()):
            errors.append(f"{rev}: result labels {sorted(got.keys())!r} != {sorted(expected.keys())!r}")
        elif got != expected:
            errors.append(f"{rev}: got {got!r}, expected {expected!r}")
    return errors


def build_structured_result(results, signature_unchanged):
    """Build the retained structured mapping result from actual oracle outputs."""
    return {
        "function": EXPECTED_FUNCTION,
        "signature": EXPECTED_SIGNATURE,
        "signature_unchanged": bool(signature_unchanged),
        "inputs": dict(EXPECTED_INPUTS),
        "base": {"revision": BASE, "outputs": dict(results.get(BASE, {}))},
        "historical_map_head": {
            "revision": MAP_HEAD,
            "outputs": dict(results.get(MAP_HEAD, {})),
        },
        "final": {"revision": FINAL, "outputs": dict(results.get(FINAL, {}))},
    }


def validate_structured_result(result):
    expected = build_structured_result(EXPECTED, True)
    if result != expected:
        return [f"structured behavior result {result!r} != expected {expected!r}"]
    return []


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--result-out", default=None,
                    help="write the structured behavior result JSON to this path")
    args = ap.parse_args()
    parent = REPO / "target" / "u36-mutations"
    parent.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="behavior-", dir=parent))
    logs = out / "logs"
    logs.mkdir()
    clone = out / "repo"
    source = clone_source()
    rc, stdout, stderr, _ = git_run(["git", "clone", "-q", "--local", "--no-hardlinks", str(source), str(clone)])
    if rc != 0:
        raise SystemExit(f"clone failed: {stdout[-500:]}{stderr[-500:]}")
    verify_git_identity(clone)
    for rev in (BASE, MAP_HEAD, FINAL):
        if git_run(["git", "-C", str(clone), "cat-file", "-e", rev + "^{commit}"])[0] != 0:
            rc, stdout, stderr, _ = git_run(["git", "-C", str(clone), "fetch", "-q", str(source), rev])
            if rc != 0:
                raise SystemExit(f"fetch {rev} failed: {stdout[-500:]}{stderr[-500:]}")
    signatures = {}
    for rev in (BASE, MAP_HEAD, FINAL):
        rc, source, err, _ = git_run([
            "git", "-C", str(clone), "show", f"{rev}:karpal-verify/src/runner.rs",
        ])
        if rc != 0:
            raise SystemExit(f"git show {rev}:runner.rs failed: {source[-200:]}{err[-200:]}")
        signatures[rev] = SIGNATURE_LINE in source.splitlines()
    results = {}
    for label, rev in (("base", BASE), ("map_head", MAP_HEAD), ("final", FINAL)):
        checkout_verified(clone, rev)
        exdir = clone / "karpal-verify" / "examples"
        exdir.mkdir(parents=True, exist_ok=True)
        (exdir / "u36_parse_status_oracle.rs").write_text(EXAMPLE)
        env = dict(os.environ)
        env["RUSTUP_TOOLCHAIN"] = TOOLCHAIN
        env["CARGO_TARGET_DIR"] = str(out / f"target-{label}")
        rc, stdout, stderr, seconds = run(
            ["cargo", "run", "-q", "-p", "karpal-verify", "--example", "u36_parse_status_oracle"],
            cwd=clone, env=env)
        (logs / f"{label}.stdout.log").write_text(stdout)
        (logs / f"{label}.stderr.log").write_text(stderr + f"\n{label} exit={rc} seconds={seconds:.2f}\n")
        if rc != 0:
            results[rev] = {"error": f"cargo run rc={rc}"}
            continue
        got = parse_mapping(stdout)
        results[rev] = {"multi": got.get("multi"), "unsupported": got.get("unsupported")}
    errors = validate_results(results)
    signature_unchanged = all(signatures.values()) and signatures[BASE] == signatures[FINAL] == signatures[MAP_HEAD]
    if not signature_unchanged:
        errors.append(f"parse_smt_status signature changed or missing: {signatures!r}")
    structured = build_structured_result(results, signature_unchanged)
    errors.extend(validate_structured_result(structured))
    summary = {
        "out": str(out),
        "expected": EXPECTED,
        "results": results,
        "structured_result": structured,
        "errors": errors,
    }
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    (out / "behavior-result.json").write_text(json.dumps(structured, indent=2) + "\n")
    (out / "summary.txt").write_text(
        f"out={out}\n"
        + "".join(f"{rev} {results.get(rev)}\n" for rev in (BASE, MAP_HEAD, FINAL))
        + "".join(f"ERROR {error}\n" for error in errors)
        + f"behavior_oracle.py exit={0 if not errors else 1}\n")
    print((out / "summary.txt").read_text(), end="")
    if errors:
        sys.exit(1)
    if args.result_out is not None:
        result_path = Path(args.result_out)
        result_path.parent.mkdir(parents=True, exist_ok=True)
        result_path.write_text(json.dumps(structured, indent=2) + "\n")
    sys.exit(0)


if __name__ == "__main__":
    main()
