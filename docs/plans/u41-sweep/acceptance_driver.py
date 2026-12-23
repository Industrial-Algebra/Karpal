#!/usr/bin/env python3
# Copyright (C) 2026 Industrial Algebra
# SPDX-License-Identifier: Apache-2.0
"""U41 D14 acceptance driver: fault injection at construction.

The generator accepts a test-only fault plan through one environment variable
(KARPAL_U41_FAULT) that this driver sets when it invokes a test binary. Every
rendered statement carries a stable site identifier (fixture identity and
statement path). A fault reports delivery into the evidence directory and to
the driver log named in the plan. There is no inventory of observed commands,
no line attribution and no heuristic classifier.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

SCHEMA = "u41-acceptance-run/1"
FAULTS = [
    "output_then_failure",
    "failure_before_output",
    "failure_with_intended_status",
    "failing_builtin_write",
    "failing_read",
    "first_invocation_only",
]

# Closed declarative list of unobservable outputs: (statement_kind,
# fixture_kind) -> production cause why a delivered fault may leave the test
# green. No other undetected fault is allowed.
UNOBSERVABLE = {
    ("Emit", "Probe"): (
        "production trims probe standard output before comparing the version "
        "line, so a fault that only perturbs that output can be masked by the "
        "probe parser"
    ),
    ("Emit", "SleepingProbe"): (
        "the sleeping-probe version output follows the same production trim "
        "path as Probe"
    ),
}


class DriverError(Exception):
    pass


def resolve_root(explicit):
    if explicit:
        return Path(explicit).resolve()
    return Path(__file__).resolve().parents[3]


def git_header(root):
    head = "unknown"
    dirty = -1
    try:
        proc = subprocess.run(
            ["git", "-C", str(root), "rev-parse", "HEAD"],
            capture_output=True,
            text=True,
            timeout=20,
        )
        if proc.returncode == 0:
            head = proc.stdout.strip()
        status = subprocess.run(
            ["git", "-C", str(root), "status", "--porcelain"],
            capture_output=True,
            text=True,
            timeout=20,
        )
        if status.returncode == 0:
            dirty = len([line for line in status.stdout.splitlines() if line.strip()])
    except Exception:
        pass
    return {"root": str(root), "head": head, "dirty_count": dirty}


def unit_key(unit):
    return (
        unit["test"],
        unit["site_id"],
        unit["fixture_kind"],
        unit["statement_kind"],
        unit["fault"],
    )


def load_manifest(run_dir, root):
    run_dir = Path(run_dir).resolve()
    path = run_dir / "manifest.json"
    if not path.is_file():
        raise DriverError(f"manifest missing: {path}")
    try:
        manifest = json.loads(path.read_text())
    except Exception as error:
        raise DriverError(f"manifest unreadable: {error}")
    if manifest.get("schema") != SCHEMA:
        raise DriverError(f"manifest schema mismatch: {manifest.get('schema')!r}")
    header = git_header(root)
    if manifest.get("root") != header["root"]:
        raise DriverError("manifest root does not match the repository root")
    if manifest.get("run_dir") != str(run_dir):
        raise DriverError(
            f"manifest run_dir {manifest.get('run_dir')!r} does not match {run_dir}"
        )
    mode = manifest.get("mode")
    rule = manifest.get("selection_rule")
    if mode not in ("sampled", "full"):
        raise DriverError(f"manifest mode invalid: {mode!r}")
    if not isinstance(rule, str) or not rule:
        raise DriverError("manifest selection_rule missing")
    if mode == "full" and rule != "full":
        raise DriverError("manifest: full mode requires the full selection rule")
    if mode == "sampled" and not rule.startswith("sample:"):
        raise DriverError("manifest: sampled mode requires a sample: selection rule")
    selected = manifest.get("selected")
    if not isinstance(selected, list) or not selected:
        raise DriverError("manifest: selection is empty")
    if manifest.get("selected_count") != len(selected):
        raise DriverError("manifest: selected_count does not match selection length")
    planned = manifest.get("planned_sites")
    if not isinstance(planned, int) or planned < len(selected) or planned <= 0:
        raise DriverError("manifest: planned_sites inconsistent")
    keys = []
    for unit in selected:
        for field in ("test", "site_id", "fixture_kind", "statement_kind", "fault"):
            if not isinstance(unit.get(field), str) or not unit[field]:
                raise DriverError(f"manifest selected unit lacks {field}")
        if unit["fault"] not in FAULTS:
            raise DriverError(f"manifest: unit has unknown fault {unit['fault']!r}")
        keys.append(unit_key(unit))
    if len(set(keys)) != len(keys):
        raise DriverError("manifest: selection has duplicate units")
    if mode == "full":
        pairs = {}
        for unit in selected:
            pairs.setdefault(unit_key(unit)[:4], set()).add(unit["fault"])
        for pair, faults in pairs.items():
            if set(FAULTS) - faults:
                raise DriverError(f"manifest: full selection misses a fault for {pair}")
    return manifest, header


def load_rows(run_dir):
    path = Path(run_dir) / "results.jsonl"
    if not path.is_file():
        raise DriverError(f"results missing: {path}")
    rows = []
    for index, line in enumerate(path.read_text().splitlines(), start=1):
        if not line.strip():
            continue
        try:
            row = json.loads(line)
        except Exception as error:
            raise DriverError(f"row {index} unreadable: {error}")
        rows.append(row)
    return rows


def load_deliveries(run_dir):
    path = Path(run_dir) / "deliveries.log"
    if not path.is_file():
        return []
    delivered = []
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        parts = line.split()
        if len(parts) != 3 or parts[0] != "fault-delivered":
            raise DriverError(f"malformed delivery line: {line!r}")
        delivered.append((parts[1], parts[2]))
    return delivered


def verify_run(run_dir, root):
    errors = []
    try:
        manifest, header = load_manifest(run_dir, root)
        rows = load_rows(run_dir)
        deliveries = load_deliveries(run_dir)
    except DriverError as error:
        return False, {"errors": [str(error)]}, [str(error)]
    selected = {unit_key(unit): unit for unit in manifest["selected"]}
    seen = {}
    for row in rows:
        for field in (
            "test",
            "site_id",
            "fixture_kind",
            "statement_kind",
            "fault",
            "exit_status",
            "failed",
            "delivery",
        ):
            if field not in row:
                errors.append(f"row lacks {field}: {row}")
                break
        if errors:
            continue
        key = unit_key(row)
        if key in seen:
            errors.append(f"duplicate result for {key}")
            continue
        seen[key] = row
        if key not in selected:
            errors.append(f"result for unselected unit {key}")
    for key in selected:
        if key not in seen:
            errors.append(f"site without a result: {key}")
    # Delivered fault without a result or an unselected row.
    for site_id, fault in deliveries:
        if not any(
            row.get("site_id") == site_id and row.get("fault") == fault
            for row in rows
        ):
            errors.append(f"delivered fault without a result: {site_id} {fault}")
    detected = 0
    unfired = 0
    undetected_allowed = 0
    undetected_failure = 0
    by_fault = {fault: 0 for fault in FAULTS}
    allowed_keys = []
    unfired_sites = []
    for key, row in seen.items():
        if key not in selected:
            continue
        by_fault[row["fault"]] = by_fault.get(row["fault"], 0) + 1
        delivery = bool(row.get("delivery"))
        failed = bool(row.get("failed"))
        if not delivery:
            unfired += 1
            unfired_sites.append("|".join(key))
        elif failed:
            detected += 1
        else:
            kind_key = (row.get("statement_kind"), row.get("fixture_kind"))
            if kind_key in UNOBSERVABLE:
                undetected_allowed += 1
                allowed_keys.append(f"{kind_key[0]}/{kind_key[1]}")
            else:
                undetected_failure += 1
                errors.append(
                    "undetected fault outside the unobservable list: "
                    f"{key} ({kind_key[0]}/{kind_key[1]})"
                )
    report = {
        "schema": SCHEMA,
        "root": header["root"],
        "head": header["head"],
        "dirty_count": header["dirty_count"],
        "mode": manifest["mode"],
        "selection_rule": manifest["selection_rule"],
        "run_dir": str(Path(run_dir).resolve()),
        "selected": len(selected),
        "rows": len(rows),
        "detected": detected,
        "unfired": unfired,
        "undetected_allowed": undetected_allowed,
        "undetected_failure": undetected_failure,
        "disabled_in_manifest": 0,
        "by_fault": by_fault,
        "allowed": sorted(set(allowed_keys)),
        "unfired_sites": unfired_sites,
        "errors": errors,
    }
    return len(errors) == 0, report, errors


def run_capture(argv, cwd=None, env=None, timeout=180):
    try:
        proc = subprocess.run(
            argv,
            cwd=str(cwd) if cwd else None,
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        return proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired:
        return -9, "", "timeout"


def build_test_binaries(root, include):
    env = dict(os.environ)
    env["RUSTUP_TOOLCHAIN"] = "nightly-2026-12-11"
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    rc, out, err = run_capture(
        [
            "cargo",
            "test",
            "--offline",
            "-p",
            "karpal-verify",
            "--no-run",
            "--message-format=json",
        ],
        cwd=root,
        env=env,
        timeout=900,
    )
    if rc != 0:
        raise DriverError(f"cargo test --no-run failed: {err[-2000:]}")
    binaries = {}
    for line in out.splitlines():
        try:
            message = json.loads(line)
        except Exception:
            continue
        if message.get("reason") != "compiler-artifact":
            continue
        target = message.get("target", {})
        name = target.get("name")
        executable = message.get("executable")
        if not executable or not name:
            continue
        if "test" not in target.get("kind", []):
            continue
        if include and name not in include:
            continue
        binaries[name] = executable
    if not binaries:
        raise DriverError(f"no test binaries matched include={include}")
    return binaries


def list_tests(binary, root):
    rc, out, err = run_capture([binary, "--list", "--format", "terse"], cwd=root, timeout=60)
    if rc != 0:
        raise DriverError(f"list tests failed for {binary}: {err[-500:]}")
    tests = []
    for line in out.splitlines():
        if line.endswith(": test"):
            tests.append(line[: -len(": test")])
    return tests


def enumerate_with_names(root, binaries, enum_dir):
    """Run each test with its own enumeration log so the test name is known."""
    enum_dir.mkdir(parents=True, exist_ok=True)
    units = []
    seen = set()
    env_base = dict(os.environ)
    env_base["PYTHONDONTWRITEBYTECODE"] = "1"
    for name in sorted(binaries):
        binary = binaries[name]
        for index, test in enumerate(list_tests(binary, root)):
            if test.startswith("source_"):
                continue
            log = enum_dir / f"{name}-{index}.log"
            if log.exists():
                log.unlink()
            env = dict(env_base)
            env["KARPAL_U41_FAULT"] = f"mode=enumerate;log={log}"
            run_capture(
                [binary, "--exact", test, "--nocapture"],
                cwd=root,
                env=env,
                timeout=120,
            )
            if not log.is_file():
                continue
            for line in log.read_text().splitlines():
                parts = line.split("\t")
                if len(parts) != 5 or parts[0] != "site":
                    continue
                _, identity, site_path, statement_kind, fixture_kind = parts
                site_id = f"{identity}#{site_path}"
                key = (test, site_id, fixture_kind, statement_kind)
                if key in seen:
                    continue
                seen.add(key)
                units.append(
                    {
                        "test": test,
                        "site_id": site_id,
                        "statement_kind": statement_kind,
                        "fixture_kind": fixture_kind,
                    }
                )
    units.sort(key=lambda u: (u["test"], u["site_id"], u["fixture_kind"], u["statement_kind"]))
    return units


def select_units(units, mode, max_units):
    if mode == "full":
        selected = []
        for unit in units:
            for fault in FAULTS:
                item = dict(unit)
                item["fault"] = fault
                selected.append(item)
        return selected, "full"
    step = max(1, len(units) // max(1, max_units))
    selected = []
    for index, unit in enumerate(units):
        if index % step != 0:
            continue
        item = dict(unit)
        item["fault"] = FAULTS[(index // step) % len(FAULTS)]
        selected.append(item)
        if len(selected) >= max_units:
            break
    return selected, f"sample:every={step};cap={max_units}"


def run_selected(root, binaries, run_dir, selected, manifest_base):
    run_dir.mkdir(parents=True, exist_ok=True)
    delivery_dir = run_dir / "deliveries"
    delivery_dir.mkdir(exist_ok=True)
    results = run_dir / "results.jsonl"
    deliveries_log = run_dir / "deliveries.log"
    results.write_text("")
    deliveries_log.write_text("")
    env_base = dict(os.environ)
    env_base["PYTHONDONTWRITEBYTECODE"] = "1"
    for index, unit in enumerate(selected):
        # Map test name to binary: tests are unique across included binaries.
        binary = None
        test = unit["test"]
        for name, path in binaries.items():
            if test in list_tests(path, root):
                binary = path
                break
        if binary is None:
            raise DriverError(f"test binary not found for {test}")
        delivery_file = delivery_dir / f"unit-{index}.log"
        if delivery_file.exists():
            delivery_file.unlink()
        env = dict(env_base)
        env["KARPAL_U41_FAULT"] = (
            f"mode=fault;site={unit['site_id']};fault={unit['fault']}"
            f";log={delivery_file}"
        )
        rc, out, err = run_capture(
            [binary, "--exact", test, "--nocapture"],
            cwd=root,
            env=env,
            timeout=120,
        )
        delivered_lines = []
        if delivery_file.is_file():
            delivered_lines = [
                line
                for line in delivery_file.read_text().splitlines()
                if line.strip()
            ]
        wanted = f"fault-delivered {unit['site_id']} {unit['fault']}"
        delivery = wanted in delivered_lines
        if delivery:
            with deliveries_log.open("a") as handle:
                handle.write(wanted + "\n")
        row = {
            "test": test,
            "site_id": unit["site_id"],
            "statement_kind": unit["statement_kind"],
            "fixture_kind": unit["fixture_kind"],
            "fault": unit["fault"],
            "exit_status": rc,
            "failed": rc != 0,
            "delivery": delivery,
            "delivery_lines": delivered_lines[:5],
        }
        with results.open("a") as handle:
            handle.write(json.dumps(row, sort_keys=True) + "\n")
    return manifest_base


def cmd_run(args):
    root = resolve_root(args.root)
    header = git_header(root)
    include = [name.strip() for name in args.include.split(",") if name.strip()]
    binaries = build_test_binaries(root, set(include))
    run_dir = Path(args.run_dir).resolve()
    run_dir.mkdir(parents=True, exist_ok=True)
    for stale in ("results.jsonl", "deliveries.log", "manifest.json"):
        path = run_dir / stale
        if path.exists():
            path.unlink()
    if (run_dir / "deliveries").exists():
        shutil.rmtree(run_dir / "deliveries")
    units = enumerate_with_names(root, binaries, run_dir / "enumeration")
    if not units:
        raise DriverError("no rendered sites were enumerated")
    selected, rule = select_units(units, args.mode, args.max_units)
    manifest = {
        "schema": SCHEMA,
        "header": header,
        "root": header["root"],
        "head": header["head"],
        "dirty_count": header["dirty_count"],
        "mode": args.mode,
        "selection_rule": rule,
        "run_dir": str(run_dir),
        "planned_sites": len(units),
        "selected_count": len(selected),
        "selected": selected,
        "created_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }
    (run_dir / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    (run_dir / "units.json").write_text(
        json.dumps(units, indent=2, sort_keys=True) + "\n"
    )
    run_selected(root, binaries, run_dir, selected, manifest)
    ok, report, errors = verify_run(run_dir, root)
    print(json.dumps(report, indent=2, sort_keys=True))
    if not ok:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 2
    return 0


def cmd_verify(args):
    root = resolve_root(args.root)
    ok, report, errors = verify_run(Path(args.run_dir), root)
    print(json.dumps(report, indent=2, sort_keys=True))
    if not ok:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 2
    return 0


def write_synthetic_run(run_dir, root, rows, deliveries, mode="sampled", rule="sample:every=1;cap=8"):
    run_dir.mkdir(parents=True, exist_ok=True)
    header = git_header(root)
    selected = []
    for row in rows:
        selected.append(
            {
                "test": row["test"],
                "site_id": row["site_id"],
                "fixture_kind": row["fixture_kind"],
                "statement_kind": row["statement_kind"],
                "fault": row["fault"],
            }
        )
    manifest = {
        "schema": SCHEMA,
        "header": header,
        "root": header["root"],
        "head": header["head"],
        "dirty_count": header["dirty_count"],
        "mode": mode,
        "selection_rule": rule,
        "run_dir": str(run_dir.resolve()),
        "planned_sites": max(1, len(selected)),
        "selected_count": len(selected),
        "selected": selected,
        "created_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }
    (run_dir / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    (run_dir / "results.jsonl").write_text(
        "".join(json.dumps(row, sort_keys=True) + "\n" for row in rows)
    )
    (run_dir / "deliveries.log").write_text(
        "".join(f"fault-delivered {site} {fault}\n" for site, fault in deliveries)
    )


def cmd_selfcheck(args):
    root = resolve_root(args.root)
    base_rows = [
        {
            "test": "control_detected",
            "site_id": "demo#ss1",
            "statement_kind": "Run",
            "fixture_kind": "Tool",
            "fault": "output_then_failure",
            "exit_status": 97,
            "failed": True,
            "delivery": True,
        },
        {
            "test": "control_probe_unobservable",
            "site_id": "probe#ss1",
            "statement_kind": "Emit",
            "fixture_kind": "Probe",
            "fault": "output_then_failure",
            "exit_status": 0,
            "failed": False,
            "delivery": True,
        },
    ]
    base_deliveries = [("demo#ss1", "output_then_failure"), ("probe#ss1", "output_then_failure")]
    temp_root = Path(tempfile.mkdtemp(prefix="u41-acceptance-selfcheck-"))
    try:
        baseline = temp_root / "baseline"
        write_synthetic_run(baseline, root, base_rows, base_deliveries)
        ok, report, errors = verify_run(baseline, root)
        if not ok or report["detected"] != 1 or report["undetected_allowed"] != 1:
            raise DriverError(f"selfcheck baseline rejected: {errors}")
        print(f"demo baseline: accepted detected={report['detected']} allowed={report['undetected_allowed']}")
        demos = []
        # 1. site without a result
        case1 = temp_root / "missing-result"
        write_synthetic_run(case1, root, base_rows[:1], base_deliveries[:1])
        # extend selection with a second selected unit that has no row
        manifest = json.loads((case1 / "manifest.json").read_text())
        manifest["selected"].append(
            {
                "test": "control_probe_unobservable",
                "site_id": "probe#ss1",
                "statement_kind": "Emit",
                "fixture_kind": "Probe",
                "fault": "output_then_failure",
            }
        )
        manifest["selected_count"] = len(manifest["selected"])
        manifest["planned_sites"] = len(manifest["selected"])
        (case1 / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
        demos.append(("site-without-result", case1))
        # 2. delivered fault without a result
        case2 = temp_root / "delivered-without-result"
        write_synthetic_run(
            case2,
            root,
            base_rows,
            base_deliveries + [("ghost#ss9", "failing_read")],
        )
        demos.append(("delivered-without-result", case2))
        # 3. undetected fault outside the unobservable list
        case3 = temp_root / "undetected-outside-list"
        rows3 = [dict(base_rows[0]), dict(base_rows[1])]
        rows3[0]["failed"] = False
        rows3[0]["exit_status"] = 0
        write_synthetic_run(case3, root, rows3, base_deliveries)
        demos.append(("undetected-outside-list", case3))
        # 4. tampered manifest
        case4 = temp_root / "tampered-manifest"
        write_synthetic_run(case4, root, base_rows, base_deliveries)
        manifest = json.loads((case4 / "manifest.json").read_text())
        manifest["mode"] = "full"
        manifest["selected_count"] = manifest["selected_count"] + 1
        (case4 / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
        demos.append(("tampered-manifest", case4))
        expected = {
            "site-without-result": "site without a result",
            "delivered-without-result": "delivered fault without a result",
            "undetected-outside-list": "undetected fault outside",
            "tampered-manifest": "manifest",
        }
        for name, case in demos:
            ok, report, errors = verify_run(case, root)
            if ok:
                raise DriverError(f"selfcheck demo {name} was NOT refused")
            if not any(expected[name] in error for error in errors):
                raise DriverError(
                    f"selfcheck demo {name} refused for wrong reason: {errors}"
                )
            print(f"demo {name}: refused ({errors[0]})")
        return 0
    finally:
        shutil.rmtree(temp_root, ignore_errors=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description="U41 acceptance driver")
    parser.add_argument("--root", default=None)
    sub = parser.add_subparsers(dest="command", required=True)
    run = sub.add_parser("run")
    run.add_argument("--mode", choices=["sampled", "full"], default="sampled")
    run.add_argument("--include", default="fixture_discipline,deadlines,execution_receipt")
    run.add_argument("--max-units", type=int, default=8)
    run.add_argument("--run-dir", required=True)
    run.set_defaults(func=cmd_run)
    verify = sub.add_parser("verify")
    verify.add_argument("--run-dir", required=True)
    verify.set_defaults(func=cmd_verify)
    selfcheck = sub.add_parser("selfcheck")
    selfcheck.set_defaults(func=cmd_selfcheck)
    args = parser.parse_args(argv)
    try:
        return args.func(args)
    except DriverError as error:
        print(f"ERROR: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
