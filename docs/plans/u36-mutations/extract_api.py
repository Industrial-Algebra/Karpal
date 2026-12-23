#!/usr/bin/env python3
"""Re-extract the incremental 4312216c..1fac76f public-line diff in a fresh clone.

All git operations are confined to a fresh disposable clone under a fresh
target/u36-mutations directory, with repo-local GIT_* environment removed and
the resolved gitdir/worktree verified to be that clone before checkout. The
governing worktree is never modified. Scope is exactly karpal-verify/src and
karpal-verify/tests with the exact `^[+-]\\s*pub ` line pattern, occurrence
counted per (file, side). Writes raw/source/fixture files and records JSON,
checks revision identity, compares the parsed object and byte-for-byte
serialization with retained api-records.json when present, and reports
fresh SHA-256. --init-retained writes the first retained record copy.
"""
from pathlib import Path
import hashlib, json, os, re, shutil, subprocess, sys, tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
RETAINED = HERE / "api-records.json"
BASE = "4312216c1cf855edad54e21ec7da8353e7b9418e"
HEAD = "1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2"
PATHS = ["karpal-verify/src", "karpal-verify/tests"]
LINE_RE = re.compile(r"^[+-]\s*pub ")


class DuplicateKeyError(ValueError):
    pass


def _reject_duplicate_keys(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise DuplicateKeyError(f"duplicate JSON key: {key!r}")
        obj[key] = value
    return obj


def strict_json_loads(data, label="JSON"):
    if isinstance(data, (bytes, bytearray)):
        data = data.decode("utf-8")
    try:
        return json.loads(data, object_pairs_hook=_reject_duplicate_keys)
    except DuplicateKeyError:
        raise
    except Exception as exc:
        raise ValueError(f"{label} is not valid JSON: {exc}") from exc


def git_clean_env():
    return {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}


def run(argv, cwd=None, env=None, timeout=120):
    try:
        p = subprocess.run(argv, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired as e:
        return "timeout", str(e.stdout or ""), str(e.stderr or "")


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
    rc, out, err = git_run([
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


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default=BASE)
    ap.add_argument("--head", default=HEAD)
    ap.add_argument("--retained", default=str(RETAINED))
    ap.add_argument("--init-retained", action="store_true")
    args = ap.parse_args()
    base = args.base
    head = args.head
    retained_path = Path(args.retained)
    init_retained = args.init_retained
    out_parent = REPO / "target" / "u36-mutations"
    out_parent.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="api-extract-", dir=out_parent))
    clone = out / "repo"
    source = clone_source()
    rc, log, err = git_run(["git", "clone", "-q", "--local", "--no-hardlinks", str(source), str(clone)])
    if rc != 0:
        raise SystemExit(f"clone failed: {log[-500:]}{err[-500:]}")
    verify_git_identity(clone)
    for rev in (base, head):
        if git_run(["git", "-C", str(clone), "cat-file", "-e", rev + "^{commit}"])[0] != 0:
            rc, log, err = git_run(["git", "-C", str(clone), "fetch", "-q", str(source), rev])
            if rc != 0:
                raise SystemExit(f"fetch {rev} failed: {log[-500:]}{err[-500:]}")
    verify_git_identity(clone)
    rc, log, err = git_run(["git", "-C", str(clone), "checkout", "-q", "--detach", head])
    if rc != 0:
        raise SystemExit(f"checkout failed: {log[-500:]}{err[-500:]}")
    verify_git_identity(clone)
    rc, got, _ = git_run(["git", "-C", str(clone), "rev-parse", "HEAD"])
    if rc != 0 or got.strip() != head:
        raise SystemExit(f"revision identity mismatch: {got.strip()!r} != {head}")
    rc, diff, err = git_run([
        "git", "-C", str(clone), "diff", "--unified=0", base, head, "--", *PATHS,
    ])
    if rc != 0:
        raise SystemExit(f"diff failed: {diff[-500:]}{err[-500:]}")
    counters = {}
    records = []
    cur_file = None
    for line in diff.splitlines():
        if line.startswith("+++ b/"):
            cur_file = line[6:]
            continue
        if line.startswith("+++") or line.startswith("---") or line.startswith("@@"):
            continue
        if cur_file is None or line[:1] not in ("+", "-"):
            continue
        if not LINE_RE.match(line):
            continue
        side = line[0]
        key = (cur_file, side)
        counters[key] = counters.get(key, 0) + 1
        records.append({
            "file": cur_file,
            "side": side,
            "text": line,
            "occurrence": counters[key],
        })
    raw = records
    fixture = [r for r in raw if r["file"].startswith("karpal-verify/tests/")]
    source_rows = [r for r in raw if not r["file"].startswith("karpal-verify/tests/")]
    obj = {"base": base, "head": head, "raw": raw, "source": source_rows, "fixture": fixture}
    (out / "api-raw.txt").write_text("\n".join(r["text"] for r in raw) + ("\n" if raw else ""))
    (out / "api-source.txt").write_text("\n".join(r["text"] for r in source_rows) + ("\n" if source_rows else ""))
    serialized = json.dumps(obj, indent=2)
    (out / "api-records.json").write_text(serialized)
    print(f"output_dir={out}")
    print(f"raw={len(raw)} production={len(source_rows)} fixture={len(fixture)}")
    files = sorted({r["file"] for r in source_rows})
    print(f"production_files={len(files)}")
    for r in raw:
        print(f"{r['file']} {r['side']} {r['occurrence']} {r['text']}")
    print(f"sha256={hashlib.sha256((out / 'api-records.json').read_bytes()).hexdigest()}")
    if init_retained:
        retained_path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(out / "api-records.json", retained_path)
        print("retained_written=True")
    if retained_path.exists():
        retained_bytes = retained_path.read_bytes()
        retained = strict_json_loads(retained_bytes, "retained api-records.json")
        semantic_equal = obj == retained
        byte_equal = serialized.encode() == retained_bytes
        print(f"semantic_equal={semantic_equal} byte_equal={byte_equal}")
        if not semantic_equal:
            raise SystemExit("fresh extraction differs semantically from retained api-records.json")
        if not byte_equal:
            raise SystemExit("fresh extraction serialization differs from retained api-records.json")
    print("extract_api.py exit=0")


if __name__ == "__main__":
    main()
