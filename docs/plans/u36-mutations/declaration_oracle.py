#!/usr/bin/env python3
"""Complete-declaration oracle for public function headers in the seven
changed production files between 4312216c and 1fac76f.

This is deliberately separate from the `^[+-]\\s*pub ` line extractor in
extract_api.py. A public function header can span continuation lines; a
changed parameter/return type on such a line produces no changed line that
matches the line regex. This oracle masks Rust comments/strings, finds every
`pub fn` (including const/unsafe/async qualifiers), scans the whole declaration
header through its opening body brace or terminating semicolon across
continuation lines, normalizes whitespace, and compares the complete header
multisets at base and head for every changed production file.

All git operations are confined to a fresh disposable clone under
target/u36-mutations, with repository-local GIT_* environment removed and the
clone gitdir/worktree verified before reading. The governing worktree is never
modified. No cargo/prover is run.
"""
from pathlib import Path
from collections import Counter
import argparse, difflib, json, os, re, subprocess, sys, tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BASE = "4312216c1cf855edad54e21ec7da8353e7b9418e"
HEAD = "1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2"
FILES = [
    "karpal-verify/src/json.rs",
    "karpal-verify/src/kani.rs",
    "karpal-verify/src/obligation.rs",
    "karpal-verify/src/report.rs",
    "karpal-verify/src/runner.rs",
    "karpal-verify/src/smt.rs",
    "karpal-verify/src/trust.rs",
]

EXPECTED_PER_FILE = {
    "karpal-verify/src/json.rs": 9,
    "karpal-verify/src/kani.rs": 2,
    "karpal-verify/src/obligation.rs": 63,
    "karpal-verify/src/report.rs": 27,
    "karpal-verify/src/runner.rs": 28,
    "karpal-verify/src/smt.rs": 3,
    "karpal-verify/src/trust.rs": 15,
}
EXPECTED_FILES = list(EXPECTED_PER_FILE)
EXPECTED_TOTAL = 147


def validate_declaration_counts(per_file, total_base, total_head, total_changed):
    """Validate computed per-file declaration counts against the pinned inventory."""
    errors = []
    expected_keys = EXPECTED_FILES
    observed_keys = list(per_file)
    missing = [rel for rel in expected_keys if rel not in per_file]
    unexpected = [rel for rel in observed_keys if rel not in EXPECTED_PER_FILE]
    if missing:
        errors.append("missing declaration file(s): " + ", ".join(missing))
    if unexpected:
        errors.append("unexpected declaration file(s): " + ", ".join(unexpected))
    if len(observed_keys) != len(set(observed_keys)):
        errors.append("duplicate declaration file(s) in observed counts")
    for rel in expected_keys:
        got = per_file.get(rel)
        if type(got) is not int:
            errors.append(f"{rel}: declaration count has wrong type {type(got).__name__}")
        elif got != EXPECTED_PER_FILE[rel]:
            errors.append(f"{rel}: declaration count {got} != expected {EXPECTED_PER_FILE[rel]}")
    if type(total_base) is not int or total_base != EXPECTED_TOTAL:
        errors.append(f"total base declarations {total_base!r} != expected {EXPECTED_TOTAL}")
    if type(total_head) is not int or total_head != EXPECTED_TOTAL:
        errors.append(f"total head declarations {total_head!r} != expected {EXPECTED_TOTAL}")
    if type(total_changed) is not int or total_changed != 0:
        errors.append(f"total changed declarations {total_changed!r} != expected 0")
    return errors

PUB_FN_RE = re.compile(
    r"\bpub\s+(?:(?:const|async|unsafe|extern)\s+)*fn\b"
)

CONTINUATION_SAMPLE = '''pub fn decode_top_level_string_field_with_work(
    record: &str,
    key: &str,
) -> (Result<Option<String>, JsonRecordError>, JsonWorkReport) {
    unimplemented!()
}
'''


def mask_rust(src):
    """Replace comments and string/char literals with spaces, preserving offsets/newlines."""
    out = list(src)
    n = len(src)

    def blank(a, b):
        for k in range(a, min(b, n)):
            if out[k] != "\n":
                out[k] = " "

    i = 0
    while i < n:
        if src.startswith("//", i):
            j = src.find("\n", i)
            if j == -1:
                j = n
            blank(i, j)
            i = j
            continue
        if src.startswith("/*", i):
            depth = 1
            j = i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth += 1
                    j += 2
                elif src.startswith("*/", j):
                    depth -= 1
                    j += 2
                else:
                    j += 1
            blank(i, j)
            i = j
            continue
        ch = src[i]
        if ch == "r" and i + 1 < n and (src[i + 1] == '"' or src[i + 1] == "#"):
            j = i + 1
            hashes = 0
            while j < n and src[j] == "#":
                hashes += 1
                j += 1
            if j < n and src[j] == '"':
                j += 1
                closing = '"' + "#" * hashes
                k = src.find(closing, j)
                j = n if k == -1 else k + len(closing)
                blank(i, j)
                i = j
                continue
        if ch == '"':
            j = i + 1
            while j < n:
                if src[j] == "\\":
                    j += 2
                    continue
                if src[j] == '"':
                    j += 1
                    break
                j += 1
            blank(i, j)
            i = j
            continue
        if ch == "'":
            # Char literal only; otherwise a lifetime marker (not masked).
            if i + 1 < n and src[i + 1] == "\\":
                j = i + 2
                while j < n and src[j] != "'":
                    j += 1
                if j < n:
                    blank(i, j + 1)
                    i = j + 1
                    continue
            elif i + 2 < n and src[i + 2] == "'":
                blank(i, i + 3)
                i += 3
                continue
        i += 1
    return "".join(out)


def extract_public_functions(src):
    """Return normalized complete declaration headers for all public functions."""
    masked = mask_rust(src)
    declarations = []
    pos = 0
    while True:
        m = PUB_FN_RE.search(masked, pos)
        if not m:
            break
        start = m.start()
        paren = bracket = angle = 0
        j = start
        term_char = None
        end = None
        while j < len(masked):
            c = masked[j]
            if c == "(":
                paren += 1
            elif c == ")":
                paren = max(0, paren - 1)
            elif c == "[":
                bracket += 1
            elif c == "]":
                bracket = max(0, bracket - 1)
            elif c == "<":
                if not (j > 0 and masked[j - 1] == "-"):
                    angle += 1
            elif c == ">":
                if not (j > 0 and masked[j - 1] == "-"):
                    angle = max(0, angle - 1)
            elif c == "{":
                if paren == 0 and bracket == 0 and angle == 0:
                    term_char = "{"
                    end = j
                    break
            elif c == ";":
                if paren == 0 and bracket == 0 and angle == 0:
                    term_char = ";"
                    end = j + 1
                    break
            j += 1
        if end is None:
            raise ValueError(f"unterminated public function declaration at offset {start}")
        raw = masked[start:end]
        if term_char == "{":
            raw = raw + "{"
        header = re.sub(r"\s+", " ", raw).strip()
        declarations.append(header)
        pos = end
    return declarations


def compare_sources(base_src, head_src):
    before = extract_public_functions(base_src)
    after = extract_public_functions(head_src)
    cb, ca = Counter(before), Counter(after)
    changed = len(cb - ca) + len(ca - cb)
    return before, after, changed


def continuation_line_mutation_probe():
    """A continuation-line parameter edit must be caught here and missed by regex."""
    mutated = CONTINUATION_SAMPLE.replace("    key: &str,\n", "    key: String,\n", 1)
    if mutated == CONTINUATION_SAMPLE:
        return False, "continuation mutation anchor missing"
    before = extract_public_functions(CONTINUATION_SAMPLE)
    after = extract_public_functions(mutated)
    if len(before) != 1 or len(after) != 1:
        return False, f"unexpected declaration count before={len(before)} after={len(after)}"
    if before == after:
        return False, "complete-declaration comparison did not detect continuation-line mutation"
    diff = list(difflib.unified_diff(
        CONTINUATION_SAMPLE.splitlines(), mutated.splitlines(), lineterm=""
    ))
    regex_hits = [
        ln for ln in diff
        if re.match(r"^[+-]\s*pub ", ln)
    ]
    if regex_hits:
        return False, f"pub-line regex unexpectedly matched continuation edit: {regex_hits!r}"
    return True, before[0] + " => " + after[0]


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
    ap = argparse.ArgumentParser()
    ap.add_argument("--continuation-probe", action="store_true",
                    help="run only the continuation-line mutation probe")
    ap.add_argument("--result-out", default=None,
                    help="write the structured declaration result JSON to this path")
    args = ap.parse_args()
    ok, detail = continuation_line_mutation_probe()
    if not ok:
        print(f"FAIL continuation-line mutation probe: {detail}", file=sys.stderr)
        sys.exit(1)
    print("continuation-line mutation probe: PASS (complete declaration changed; pub-line regex diff has 0 matches)")
    if args.continuation_probe:
        print("declaration_oracle.py exit=0")
        return

    out_parent = REPO / "target" / "u36-mutations"
    out_parent.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="declaration-", dir=out_parent))
    clone = out / "repo"
    source = clone_source()
    rc, log, err = git_run(["git", "clone", "-q", "--local", "--no-hardlinks", str(source), str(clone)])
    if rc != 0:
        raise SystemExit(f"clone failed: {log[-500:]}{err[-500:]}")
    verify_git_identity(clone)
    for rev in (BASE, HEAD):
        if git_run(["git", "-C", str(clone), "cat-file", "-e", rev + "^{commit}"])[0] != 0:
            rc, log, err = git_run(["git", "-C", str(clone), "fetch", "-q", str(source), rev])
            if rc != 0:
                raise SystemExit(f"fetch {rev} failed: {log[-500:]}{err[-500:]}")
    verify_git_identity(clone)

    total_base = total_head = total_changed = 0
    per_file = {}
    for rel in FILES:
        texts = []
        for rev in (BASE, HEAD):
            rc, content, err = git_run(["git", "-C", str(clone), "show", f"{rev}:{rel}"])
            if rc != 0:
                raise SystemExit(f"git show {rev}:{rel} failed: {content[-200:]}{err[-200:]}")
            texts.append(content)
        base_decls, head_decls, changed = compare_sources(texts[0], texts[1])
        total_base += len(base_decls)
        total_head += len(head_decls)
        total_changed += changed
        per_file[rel] = len(head_decls)
        print(f"{rel} declarations base={len(base_decls)} head={len(head_decls)} changed={changed}")
    print(f"total declarations base={total_base} head={total_head} changed={total_changed}")
    # Reproducible continuation-line mutation probe on the actual HEAD json.rs.
    rc, head_json, err = git_run([
        "git", "-C", str(clone), "show", f"{HEAD}:karpal-verify/src/json.rs",
    ])
    if rc != 0:
        raise SystemExit(f"git show HEAD json.rs failed: {head_json[-200:]}{err[-200:]}")
    old_header = (
        "pub fn decode_top_level_string_field_with_work(\n"
        "    record: &str,\n"
        "    key: &str,"
    )
    if old_header not in head_json:
        raise SystemExit("actual HEAD continuation-line mutation anchor missing")
    mutated_json = head_json.replace(
        old_header,
        old_header.replace("    key: &str,", "    key: String,", 1),
        1,
    )
    before, after, changed = compare_sources(head_json, mutated_json)
    if changed == 0 or len(before) != len(after):
        print("actual HEAD json.rs continuation-line mutation probe: FAIL", file=sys.stderr)
        sys.exit(1)
    diff = list(difflib.unified_diff(
        head_json.splitlines(), mutated_json.splitlines(), lineterm=""
    ))
    regex_hits = [ln for ln in diff if re.match(r"^[+-]\s*pub ", ln)]
    if regex_hits:
        print(f"actual continuation mutation unexpectedly matched pub regex: {regex_hits!r}", file=sys.stderr)
        sys.exit(1)
    print("actual HEAD json.rs continuation-line mutation probe: PASS (declaration changed, regex pub-line diff empty)")
    print(f"output_dir={out}")
    errors = validate_declaration_counts(per_file, total_base, total_head, total_changed)
    if total_base != total_head or total_changed != 0:
        errors.append("declaration base/head totals differ or headers changed")
    result = {
        "files": list(FILES),
        "headers": {
            "base": total_base,
            "head": total_head,
            "changed": total_changed,
            "per_file": per_file,
        },
        "continuation_mutation_control": {
            "detected": True,
            "pub_line_regex_matches": len(regex_hits),
            "anchor_file": "karpal-verify/src/json.rs",
            "anchor_function": "decode_top_level_string_field_with_work",
        },
    }
    (out / "declaration-result.json").write_text(
        json.dumps(result, indent=2) + "\n"
    )
    if errors:
        for error in errors:
            print(f"FAIL declaration oracle: {error}", file=sys.stderr)
        print("declaration_oracle.py exit=1", file=sys.stderr)
        sys.exit(1)
    if args.result_out is not None:
        result_path = Path(args.result_out)
        result_path.parent.mkdir(parents=True, exist_ok=True)
        result_path.write_text(json.dumps(result, indent=2) + "\n")
    print("declaration_oracle.py exit=0")


if __name__ == "__main__":
    main()
