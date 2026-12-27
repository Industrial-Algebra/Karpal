#!/usr/bin/env python3
"""Re-extract the cumulative 2453b82..4312216 public-line diff in a fresh clone.

All git operations are confined to a fresh disposable clone under a fresh
target/u31-mutations directory, with repo-local GIT_* environment removed and
the resolved gitdir/worktree verified to be that clone before checkout. The
governing worktree is never modified. Scope is exactly karpal-verify/src and
karpal-verify/tests with the exact `^[+-]\\s*pub ` line pattern, occurrence
counted per (file, side). Writes raw/source/fixture files and records JSON,
checks revision identity, compares the parsed object and byte-for-byte
serialization with retained api-records.json, and reports fresh SHA-256.
"""
from pathlib import Path
import hashlib, json, re, sys, tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from mutation_support import clone_source, git_run, verify_git_identity

REPO = HERE.parents[2]
RETAINED = HERE / "api-records.json"
BASE = "2453b82d0eac9125e8d84b4a8eeaed97ad152477"
HEAD = "4312216c1cf855edad54e21ec7da8353e7b9418e"
PATHS = ["karpal-verify/src", "karpal-verify/tests"]
LINE_RE = re.compile(r"^[+-]\s*pub ")

def main():
    out_parent = REPO / "target" / "u31-mutations"
    out_parent.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="api-extract-", dir=out_parent))
    clone = out / "repo"
    source = clone_source()
    rc, log, _ = git_run([
        "git", "clone", "-q", "--local", "--no-hardlinks", str(source), str(clone),
    ])
    if rc != 0:
        raise SystemExit(f"clone failed: {log[-500:]}")
    verify_git_identity(clone)
    for rev in (BASE, HEAD):
        if git_run(["git", "-C", str(clone), "cat-file", "-e", rev + "^{commit}"])[0] != 0:
            rc, log, _ = git_run(["git", "-C", str(clone), "fetch", "-q", str(source), rev])
            if rc != 0:
                raise SystemExit(f"fetch {rev} failed: {log[-500:]}")
    verify_git_identity(clone)
    rc, log, _ = git_run(["git", "-C", str(clone), "checkout", "-q", "--detach", HEAD])
    if rc != 0:
        raise SystemExit(f"checkout failed: {log[-500:]}")
    verify_git_identity(clone)
    rc, got, _ = git_run(["git", "-C", str(clone), "rev-parse", "HEAD"])
    if rc != 0 or got.strip() != HEAD:
        raise SystemExit(f"revision identity mismatch: {got.strip()!r} != {HEAD}")
    rc, diff, _ = git_run([
        "git", "-C", str(clone), "diff", "--unified=0", BASE, HEAD, "--", *PATHS,
    ])
    if rc != 0:
        raise SystemExit(f"diff failed: {diff[-500:]}")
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
    obj = {"base": BASE, "head": HEAD, "raw": raw, "source": source_rows, "fixture": fixture}
    (out / "api-raw.txt").write_text("\n".join(r["text"] for r in raw) + "\n")
    (out / "api-source.txt").write_text("\n".join(r["text"] for r in source_rows) + "\n")
    serialized = json.dumps(obj, indent=2)
    (out / "api-records.json").write_text(serialized)
    retained_bytes = RETAINED.read_bytes()
    retained = json.loads(retained_bytes)
    semantic_equal = obj == retained
    byte_equal = serialized.encode() == retained_bytes
    if not semantic_equal:
        raise SystemExit("fresh extraction differs semantically from retained api-records.json")
    print(f"output_dir={out}")
    print(f"raw={len(raw)} source={len(source_rows)} fixture={len(fixture)}")
    print(f"sha256={hashlib.sha256((out / 'api-records.json').read_bytes()).hexdigest()}")
    print(f"semantic_equal={semantic_equal} byte_equal={byte_equal}")
    if not byte_equal:
        raise SystemExit("fresh extraction serialization differs from retained api-records.json")
    print("extract_api.py exit=0")

if __name__ == "__main__":
    main()
