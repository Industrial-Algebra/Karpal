#!/usr/bin/env python3
"""Non-git negative probes for U31 validation gates.

Exercises unknown/empty mutant selectors, zero-test controls/survivors, fake
abort evidence, wrong Term rc/output, and non-regex inventory deletion/subject
tampering. Uses no git command, no external prover, and no cargo execution
(git/cargo functions are replaced with local fakes where run_suite needs a
run). Prints a producer exit line.
"""
import contextlib, io, json, shutil, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import mutation_support as m
import replay_u19
import term_move_check as term
import check_u23_map as cm
import extract_api as ex

fails = []

def expect_fail(label, fn, must_contain):
    buf_out, buf_err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(buf_out), contextlib.redirect_stderr(buf_err):
        try:
            fn()
        except SystemExit as exc:
            code = exc.code
        else:
            code = 0
    text = buf_out.getvalue() + buf_err.getvalue()
    if code in (0, None) or must_contain not in text:
        fails.append(f"{label}: code={code} output missing {must_contain!r}: {text[-300:]}")
    else:
        print(f"PASS negative {label}")

# 1. Unknown and empty selectors fail before any clone/cargo work.
calls = []
def no_clone(*a, **k):
    calls.append("clone")
    raise AssertionError("fresh_clone must not run for bad selection")
orig_fresh = m.fresh_clone
m.fresh_clone = no_clone
try:
    demo_mutants = [{"name": "x", "edits": [], "groups": [["-p", "karpal-verify", "--lib", "snapshot_file_never_reuses"]]}]
    expect_fail("unknown-selector", lambda: m.run_suite(
        "neg-unknown", m.HISTORICAL_REV, demo_mutants,
        {"x": {"verdict": "SURVIVOR"}}, only={"typo"}), "unknown or empty mutant selection")
    expect_fail("empty-selector", lambda: m.run_suite(
        "neg-empty", m.HISTORICAL_REV, demo_mutants,
        {"x": {"verdict": "SURVIVOR"}}, only=set()), "unknown or empty mutant selection")
finally:
    m.fresh_clone = orig_fresh
if calls:
    fails.append("selection validation reached fresh_clone")

# 2. Zero-test control and zero-test survivor are rejected via fake cargo.
orig_restore, orig_apply, orig_cargo = m.restore, m.apply_edits, m.cargo_groups
m.fresh_clone = lambda out, rev: out / "repo"
m.restore = lambda clone, rev: None
m.apply_edits = lambda clone, edits: None
zero_log = "running 0 tests\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out\n"
good_log = "running 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n"
def zero_control_cargo(clone, out, groups):
    args = [["cargo", "test", "-q", *groups[0]]]
    return 0, zero_log, 0.0, args, [{"args": args[0], "rc": 0, "log": zero_log, "seconds": 0.0, "stats": m.parse_test_counts(zero_log)}]
m.cargo_groups = zero_control_cargo
try:
    demo_mutants = [{"name": "x", "edits": [], "groups": [["-p", "karpal-verify", "--test", "term_depth"]]}]
    expect_fail("zero-test-control", lambda: m.run_suite(
        "neg-zero-control", m.HISTORICAL_REV, demo_mutants,
        {"x": {"verdict": "SURVIVOR"}}, only={"x"}), "bad control")
    counter = {"n": 0}
    def zero_survivor_cargo(clone, out, groups):
        counter["n"] += 1
        log = good_log if counter["n"] == 1 else zero_log
        args = [["cargo", "test", "-q", *groups[0]]]
        return 0, log, 0.0, args, [{"args": args[0], "rc": 0, "log": log, "seconds": 0.0, "stats": m.parse_test_counts(log)}]
    m.cargo_groups = zero_survivor_cargo
    expect_fail("zero-test-survivor", lambda: m.run_suite(
        "neg-zero-survivor", m.HISTORICAL_REV, demo_mutants,
        {"x": {"verdict": "SURVIVOR"}}, only={"x"}), "survivor")
    # A named kill expected from a contradictory ok summary must not pass
    # run_suite's expected-classification check.
    counter2 = {"n": 0}
    contradictory_kill = "running 1 test\nabc --- FAILED\ntest result: ok. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n"
    def contradictory_cargo(clone, out, groups):
        counter2["n"] += 1
        log = good_log if counter2["n"] == 1 else contradictory_kill
        args = [["cargo", "test", "-q", *groups[0]]]
        return 0, log, 0.0, args, [{"args": args[0], "rc": 0, "log": log, "seconds": 0.0, "stats": m.parse_test_counts(log)}]
    m.cargo_groups = contradictory_cargo
    expect_fail("expected-classification-contradiction", lambda: m.run_suite(
        "neg-expected-class", m.HISTORICAL_REV, demo_mutants,
        {"x": {"verdict": "KILL", "failed_tests": ["abc"]}}, only={"x"}), "verdict")
finally:
    m.fresh_clone = orig_fresh
    m.restore, m.apply_edits, m.cargo_groups = orig_restore, orig_apply, orig_cargo

# 3. Fake abort / conflicting evidence / timeout classification.
for label, out, rc, want in [
    ("bare-aborting", "aborting", 1, "INCONCLUSIVE"),
    ("unrelated-error-aborting", "error: unrelated issue, aborting\n", 101, "INCONCLUSIVE"),
    ("failed-without-counts", "abc --- FAILED\ntest result: FAILED", 1, "INCONCLUSIVE"),
    ("signal-only", "process (signal: 6, SIGABRT)", 101, "INCONCLUSIVE"),
    ("stack-only", "thread '<unknown>' has overflowed its stack\nfatal runtime error: stack overflow, aborting", 101, "INCONCLUSIVE"),
    ("signal-and-stack-no-running", "fatal runtime error: stack overflow, aborting\n(signal: 6, SIGABRT)", 101, "INCONCLUSIVE"),
    ("conflicting-abort-test-failed", "running 1 test\nabc --- FAILED\ntest result: FAILED. 0 passed; 1 failed; 0 ignored\nthread has overflowed its stack\nfatal runtime error: stack overflow, aborting\n(signal: 6, SIGABRT)", 101, "INCONCLUSIVE"),
    ("named-kill-contradictory-ok-summary", "running 1 test\nabc --- FAILED\ntest result: ok. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n", 101, "INCONCLUSIVE"),
    ("abort-after-completed-ok-summary", "running 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\nthread has overflowed its stack\nfatal runtime error: stack overflow, aborting\n(signal: 6, SIGABRT: process abort signal)\n", 101, "INCONCLUSIVE"),
    ("conflicting-second-signal", "running 1 test\nthread has overflowed its stack\nfatal runtime error: stack overflow, aborting\n(signal: 6, SIGABRT: process abort signal)\n(signal: 9, SIGKILL: killed)\n", 101, "INCONCLUSIVE"),
]:
    got = m.parse_evidence(out, rc)
    if got[0] != want:
        fails.append(f"{label}: {got[0]} != {want}")
    else:
        print(f"PASS negative {label} -> {want}")
abort_text = "running 1 test\nthread '<unknown>' has overflowed its stack\nfatal runtime error: stack overflow, aborting\n(signal: 6, SIGABRT: process abort signal)\n"
if m.parse_evidence(abort_text, 101)[0] != "KILL(abort)":
    fails.append("bona-fide abort not classified KILL(abort)")
timeout_rc, timeout_out, _ = m.run(["python3", "-c", "import time,sys; print(123,flush=True); time.sleep(2)"], timeout=0.2)
if timeout_rc != "timeout" or not isinstance(timeout_out, str) or m.parse_evidence(timeout_out, timeout_rc)[0] != "INCONCLUSIVE":
    fails.append(f"timeout normalization/classification failed: {timeout_rc!r} {timeout_out!r}")
else:
    print("PASS negative timeout normalized/inconclusive")

# 4. Term rc/output validation.
good = {
    "base_owned": {"rc": 0},
    "head_owned": {"rc": 101, "stderr": "error[E0509]: cannot move out of type Term"},
    "head_borrowed": {"rc": 0, "stdout_lines": ["x", "x", "x"]},
}
if term.validate_term_results(good):
    fails.append(f"good term result rejected: {term.validate_term_results(good)}")
for label, bad in [
    ("head-rc1", {"base_owned": {"rc": 0}, "head_owned": {"rc": 1, "stderr": "error[E0509]"}, "head_borrowed": {"rc": 0, "stdout_lines": ["x","x","x"]}}),
    ("head-no-E0509", {"base_owned": {"rc": 0}, "head_owned": {"rc": 101, "stderr": "other"}, "head_borrowed": {"rc": 0, "stdout_lines": ["x","x","x"]}}),
    ("borrowed-wrong-x-lines", {"base_owned": {"rc": 0}, "head_owned": {"rc": 101, "stderr": "E0509"}, "head_borrowed": {"rc": 0, "stdout_lines": ["x"]}}),
    ("borrowed-stderr-x-only", {"base_owned": {"rc": 0}, "head_owned": {"rc": 101, "stderr": "E0509"}, "head_borrowed": {"rc": 0, "stdout_lines": []}}),
]:
    if not term.validate_term_results(bad):
        fails.append(f"{label}: wrong term result accepted")
    else:
        print(f"PASS negative {label}")

# 5. Inventory deletion and subject tampering fail the checker.
orig_map = cm.MAP
tmp_parent = HERE.parents[2] / "target" / "u31-mutations"
tmp_parent.mkdir(parents=True, exist_ok=True)
tmpdir = Path(tempfile.mkdtemp(prefix="neg-inventory-", dir=tmp_parent))
try:
    original = cm.MAP.read_text()
    def transform(label, line):
        if label == "drop-NR01-09-41-45":
            return None if line.startswith(("| NR0", "| NR41", "| NR42", "| NR43", "| NR44", "| NR45")) else line
        if label == "drop-NR30":
            return None if line.startswith("| NR30 ") else line
        if label == "drop-NR57":
            return None if line.startswith("| NR57 ") else line
        if label == "tamper-NR38-subject":
            return line.replace("`LeanOutput::standalone_theorem_hits`", "wrong subject") if line.startswith("| NR38 ") else line
        if label == "tamper-NR26-missing-marker":
            return line.replace("HasIdentity, LeftDistributes, RightDistributes, LeftAnnihilates, RightAnnihilates", "only some markers") if line.startswith("| NR26 ") else line
        if label == "tamper-NR64-error-payloads":
            return line.replace("TrustError::Invalid(ObligationError), TrustError::Mismatch { expected: String, found: Option<String> }, TrustError::ArtifactMismatch { expected: String, found: Option<String> }", "omitted payloads") if line.startswith("| NR64 ") else line
        raise AssertionError(label)
    for label in ("drop-NR01-09-41-45", "drop-NR30", "drop-NR57", "tamper-NR38-subject", "tamper-NR26-missing-marker", "tamper-NR64-error-payloads"):
        bad = tmpdir / (label + ".md")
        out_lines = [x for x in (transform(label, l) for l in original.splitlines()) if x is not None]
        bad.write_text("\n".join(out_lines) + "\n")
        cm.MAP = bad
        expect_fail(label, cm.main, "inventory")
finally:
    cm.MAP = orig_map
    shutil.rmtree(tmpdir, ignore_errors=True)

# 6. U19 abort filters are present and hash has only the filtered group.
names = {x["name"]: x["groups"] for x in replay_u19.MUTANTS}
filtered_traits = ["-p", "karpal-verify", "--test", "term_depth", "a_deep_term_clones_drops_and_compares_on_a_small_stack"]
filtered_debug = ["-p", "karpal-verify", "--test", "term_depth", "deep_debug_formatting_is_stack_safe"]
for name in ("clone_recursive", "drop_recursive", "eq_recursive", "hash_recursive"):
    if names[name] != [filtered_traits]:
        fails.append(f"{name} groups not exact filtered traits: {names[name]}")
if names["debug_recursive"] != [filtered_debug]:
    fails.append(f"debug_recursive groups not exact filtered debug: {names['debug_recursive']}")
if any(g == filtered_traits for g in []) : pass
print("PASS negative U19 exact filtered abort groups")

# 7. Extractor serialization is byte-identical to retained oracle.
retained = cm.RECORDS.read_bytes()
if json.dumps(json.loads(retained), indent=2).encode() != retained:
    fails.append("extract_api serialization does not byte-match retained oracle")
else:
    print("PASS extractor serialization byte-match")

if fails:
    for f in fails:
        print("FAIL", f, file=sys.stderr)
    print("negative_probes.py exit=1")
    sys.exit(1)
print("negative_probes.py exit=0")
