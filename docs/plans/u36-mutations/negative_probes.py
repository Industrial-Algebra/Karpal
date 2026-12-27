#!/usr/bin/env python3
"""Negative probes for the canonical U36 evidence manifest, source-result
snapshots and generated-output byte stability.

Only JSON files and generated output bytes are mutated in disposable copies
under target/; no Markdown prose is parsed or semantically edited, and no git
or cargo command is executed.
"""
from pathlib import Path
import json
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
CHECK = HERE / "check_u36_evidence.py"

REL_FILES = [
    "docs/plans/u36-mutations/evidence.json",
    "docs/plans/u36-mutations/api-records.json",
    "docs/plans/u36-mutations/api-records-u40.json",
    "docs/plans/u36-mutations/source-results/u32.json",
    "docs/plans/u36-mutations/source-results/u33.json",
    "docs/plans/u36-mutations/source-results/u34.json",
    "docs/plans/u36-mutations/source-results/u35.json",
    "docs/plans/u36-mutations/source-results/u37.json",
    "docs/plans/u36-mutations/source-results/u38.json",
    "docs/plans/u36-mutations/source-results/u39.json",
    "docs/plans/u36-mutations/source-results/declaration.json",
    "docs/plans/u36-mutations/source-results/declaration-u40.json",
    "docs/plans/u36-mutations/source-results/behavior.json",
    "docs/plans/u36-mutations/extract_api.py",
    "docs/plans/u36-mutations/behavior_oracle.py",
    "docs/plans/u36-mutations/declaration_oracle.py",
    "docs/plans/u36-mutations/render_evidence.py",
    "docs/plans/u36-mutations/check_u36_evidence.py",
    "docs/plans/audit-0.10-karpal-verify-u36-api-map.md",
    "docs/plans/audit-0.10-karpal-verify-u36-mutation-ledger.md",
    "docs/plans/u31-mutations/api-records.json",
    "docs/plans/audit-0.10-karpal-verify-u31.md",
    "docs/plans/audit-0.10-karpal-verify-u31-mutation-ledger.md",
    "docs/plans/audit-0.10-karpal-verify-u23-map.md",
]

fails = []


def make_copy():
    parent = REPO / "target"
    parent.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="u36-r2-neg-", dir=parent))
    for rel in REL_FILES:
        src = REPO / rel
        dst = root / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
    return root


def run_check(root):
    checker = root / "docs/plans/u36-mutations/check_u36_evidence.py"
    if not checker.exists():
        checker = CHECK
    p = subprocess.run(
        [sys.executable, "-B", str(checker), "--root", str(root)],
        cwd=root, capture_output=True, text=True,
    )
    return p.returncode, p.stdout + p.stderr


def _reject_duplicate_keys(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError(f"duplicate JSON key: {key!r}")
        obj[key] = value
    return obj


def edit_json(root, rel, fn):
    path = root / rel
    data = json.loads(path.read_text(), object_pairs_hook=_reject_duplicate_keys)
    fn(data)
    path.write_text(json.dumps(data, indent=2) + "\n")


def edit_text(root, rel, fn):
    path = root / rel
    path.write_text(fn(path.read_text()))


def edit_normalized_json_text(root, rel, fn):
    """Normalize before textual injection and require an actual mutation."""
    path = root / rel
    data = json.loads(path.read_text(), object_pairs_hook=_reject_duplicate_keys)
    normalized = json.dumps(data, indent=2) + "\n"
    updated = fn(normalized)
    assert updated != normalized, f"probe mutation did not apply to {rel}"
    path.write_text(updated)


def render(root):
    p = subprocess.run(
        [
            sys.executable, "-B",
            str(root / "docs/plans/u36-mutations/render_evidence.py"),
            "--root", str(root),
            "--out-dir", str(root / "docs/plans"),
        ],
        capture_output=True, text=True,
    )
    return p.returncode, p.stdout + p.stderr


def run_check_from(checker, root):
    p = subprocess.run(
        [sys.executable, "-B", str(checker), "--root", str(root)],
        cwd=root, capture_output=True, text=True,
    )
    return p.returncode, p.stdout + p.stderr


def expect_render_fail(label, mutate, needle):
    root = make_copy()
    try:
        mutate(root)
        rc, text = render(root)
        if rc == 0 or needle not in text:
            fails.append(f"{label}: renderer rc={rc}, output missing {needle!r}: {text[-600:]}")
        else:
            print(f"PASS negative-render {label}")
    finally:
        shutil.rmtree(root, ignore_errors=True)


def expect_fail_cross_root(label, mutate, needle):
    root = make_copy()
    try:
        mutate(root)
        rc, text = run_check_from(CHECK, root)
        if rc == 0 or needle not in text:
            fails.append(f"{label}: cross-root checker rc={rc}, output missing {needle!r}: {text[-600:]}")
        else:
            print(f"PASS negative-cross-root {label}")
    finally:
        shutil.rmtree(root, ignore_errors=True)


def expect_pass_regenerated(label, mutate):
    root = make_copy()
    try:
        mutate(root)
        rc, text = render(root)
        if rc != 0:
            fails.append(f"{label}: regeneration failed rc={rc}: {text[-600:]}")
            return
        rc, text = run_check(root)
        if rc != 0:
            fails.append(f"{label}: regenerated valid evidence rejected rc={rc}: {text[-600:]}")
        else:
            print(f"PASS positive {label}")
    finally:
        shutil.rmtree(root, ignore_errors=True)


def expect_fail(label, mutate, needle):
    root = make_copy()
    try:
        mutate(root)
        rc, text = run_check(root)
        if rc == 0 or needle not in text:
            fails.append(f"{label}: rc={rc}, output missing {needle!r}: {text[-600:]}")
        else:
            print(f"PASS negative {label}")
    finally:
        shutil.rmtree(root, ignore_errors=True)


def expect_pass(label, mutate=None):
    root = make_copy()
    try:
        if mutate:
            mutate(root)
        rc, text = run_check(root)
        if rc != 0:
            fails.append(f"{label}: valid evidence rejected rc={rc}: {text[-600:]}")
        else:
            print(f"PASS positive {label}")
    finally:
        shutil.rmtree(root, ignore_errors=True)


EV = "docs/plans/u36-mutations/evidence.json"
U32 = "docs/plans/u36-mutations/source-results/u32.json"
U33 = "docs/plans/u36-mutations/source-results/u33.json"
U34 = "docs/plans/u36-mutations/source-results/u34.json"
U35 = "docs/plans/u36-mutations/source-results/u35.json"
U37 = "docs/plans/u36-mutations/source-results/u37.json"
U38 = "docs/plans/u36-mutations/source-results/u38.json"
U39 = "docs/plans/u36-mutations/source-results/u39.json"
INC = "docs/plans/u36-mutations/api-records.json"
HIST = "docs/plans/u31-mutations/api-records.json"
DECL = "docs/plans/u36-mutations/source-results/declaration.json"
BEH = "docs/plans/u36-mutations/source-results/behavior.json"
API_MAP = "docs/plans/audit-0.10-karpal-verify-u36-api-map.md"
LEDGER = "docs/plans/audit-0.10-karpal-verify-u36-mutation-ledger.md"


def set_key(rel, path, value):
    def mutate(root):
        data = json.loads((root / rel).read_text(), object_pairs_hook=_reject_duplicate_keys)
        target = data
        for key in path[:-1]:
            target = target[key]
        target[path[-1]] = value
        (root / rel).write_text(json.dumps(data, indent=2) + "\n")
    return mutate


def mutate_ev(fn):
    def mutate(root):
        edit_json(root, EV, fn)
    return mutate


expect_pass("unmodified-canonical-evidence")

# Strict recursive JSON typing and duplicate-key rejection.
expect_fail(
    "count-boolean-for-zero",
    mutate_ev(lambda d: d["incremental_u36"]["extraction"]["counts"]["fixture_by_side"].__setitem__("-", False)),
    "incremental_u36 mismatch",
)
expect_fail(
    "header-float-for-int",
    mutate_ev(lambda d: d["declaration_oracle"]["headers"].__setitem__("base", 147.0)),
    "declaration_oracle mismatch",
)
expect_fail(
    "occurrence-boolean-regenerated",
    lambda r: (
        edit_json(r, EV, lambda d: d["api_inventory"]["additive_rows"][0].__setitem__("occurrence", True)),
        (lambda p: (_ for _ in ()).throw(AssertionError("regen failed")) if p[0] != 0 else None)(render(r)),
    ),
    "api_inventory.additive_rows mismatch",
)
expect_fail(
    "duplicate-mapping-key",
    lambda r: edit_normalized_json_text(r, EV, lambda t: t.replace(
        '"final": "Some(Sat)"', '"final": "Some(Unsat)", "final": "Some(Sat)"', 1
    )),
    "duplicate JSON key",
)
expect_fail(
    "duplicate-source-results-key",
    lambda r: edit_normalized_json_text(r, EV, lambda t: t.replace(
        '"source_results": {', '"source_results": {}, "source_results": {', 1
    )),
    "duplicate JSON key",
)
expect_fail(
    "duplicate-extraction-key",
    lambda r: edit_normalized_json_text(r, HIST, lambda t: t.replace(
        '"base":', '"base": "duplicate", "base":', 1
    )),
    "duplicate JSON key",
)

# Generator must read and SHA-pin the historical extraction, declaration result
# and behavior result through the manifest. Omitting or altering any one fails
# generation rather than silently reproducing byte-identical documents.
for label, rel in (
    ("historical-extraction", HIST),
    ("declaration-result", DECL),
    ("behavior-result", BEH),
):
    expect_render_fail(
        "render-missing-" + label,
        lambda r, rel=rel: (r / rel).unlink(),
        "missing referenced",
    )
    expect_render_fail(
        "render-altered-" + label,
        lambda r, rel=rel: (r / rel).write_bytes((r / rel).read_bytes() + b" "),
        "SHA-256 mismatch",
    )
    expect_render_fail(
        "render-duplicate-key-" + label,
        lambda r, rel=rel: edit_text(r, rel, lambda t: t.replace("{", '{"k":1,"k":2,', 1)),
        "duplicate JSON key",
    )
    expect_render_fail(
        "render-symlink-" + label,
        lambda r, rel=rel: ((r / rel).unlink(), (r / rel).symlink_to(REPO / rel)),
        "regular non-symlink file",
    )

# Declaration/behavior oracle scripts and retained structured results.
for script, needle in (
    ("declaration_oracle.py", "declaration oracle script SHA-256 mismatch"),
    ("behavior_oracle.py", "behavior oracle script SHA-256 mismatch"),
):
    expect_fail(
        "empty-" + script,
        lambda r, script=script: (r / "docs/plans/u36-mutations" / script).write_bytes(b""),
        needle,
    )
    expect_fail(
        "altered-" + script,
        lambda r, script=script: (r / "docs/plans/u36-mutations" / script).write_text(
            (r / "docs/plans/u36-mutations" / script).read_text() + "\n# altered\n"
        ),
        needle,
    )
expect_fail(
    "altered-declaration-result",
    lambda r: (r / "docs/plans/u36-mutations/source-results/declaration.json").write_bytes(
        (r / "docs/plans/u36-mutations/source-results/declaration.json").read_bytes() + b" "
    ),
    "declaration oracle retained structured result SHA-256 mismatch",
)
expect_fail(
    "altered-behavior-result",
    lambda r: (r / "docs/plans/u36-mutations/source-results/behavior.json").write_bytes(
        (r / "docs/plans/u36-mutations/source-results/behavior.json").read_bytes() + b" "
    ),
    "behavior oracle retained structured result SHA-256 mismatch",
)
try:
    sys.path.insert(0, str(HERE))
    import declaration_oracle as declaration_oracle_module
    import behavior_oracle as behavior_oracle_module
    missing_smt = dict(declaration_oracle_module.EXPECTED_PER_FILE)
    missing_smt.pop("karpal-verify/src/smt.rs")
    if not declaration_oracle_module.validate_declaration_counts(
        missing_smt, 144, 144, 0,
        declaration_oracle_module.EXPECTED_PER_FILE,
        declaration_oracle_module.EXPECTED_TOTAL,
    ):
        fails.append("declaration oracle count validation accepted missing smt.rs / total 144")
    else:
        print("PASS negative declaration-oracle-missing-smt-144")
    expected_behavior_results = {rev: dict(outputs) for rev, outputs in behavior_oracle_module.EXPECTED.items()}
    if behavior_oracle_module.validate_results(expected_behavior_results):
        fails.append("behavior oracle rejected exact expected mappings")
    altered_behavior_results = {rev: dict(outputs) for rev, outputs in expected_behavior_results.items()}
    altered_behavior_results[behavior_oracle_module.BASE]["multi"] = "Some(Sat)"
    if not behavior_oracle_module.validate_results(altered_behavior_results):
        fails.append("behavior oracle accepted altered mapping")
    else:
        print("PASS negative behavior-oracle-altered-mapping")
except Exception as exc:
    fails.append(f"oracle module validation harness failed: {exc}")

# Generator writer file-set and byte checks.
expect_fail(
    "generator-omits-ledger-definition",
    lambda r: (r / "docs/plans/u36-mutations/render_evidence.py").write_text(
        (r / "docs/plans/u36-mutations/render_evidence.py").read_text().replace(
            "LEDGER_REL: _render_ledger(root, evidence),", "", 1
        )
    ),
    "generator output file set mismatch",
)
expect_fail(
    "writer-omits-ledger",
    lambda r: (r / "docs/plans/u36-mutations/render_evidence.py").write_text(
        (r / "docs/plans/u36-mutations/render_evidence.py").read_text().replace(
            "for rel, data in docs.items():",
            "for rel, data in docs.items():\n        if rel == LEDGER_REL: continue",
            1,
        )
    ),
    "generator output file set mismatch",
)
expect_fail(
    "writer-emits-extra-file",
    lambda r: (r / "docs/plans/u36-mutations/render_evidence.py").write_text(
        (r / "docs/plans/u36-mutations/render_evidence.py").read_text().replace(
            "    return {rel: text.encode(\"utf-8\") for rel, text in docs.items()}",
            "    docs[\"docs/plans/extra.md\"] = \"extra\"\n    return {rel: text.encode(\"utf-8\") for rel, text in docs.items()}",
            1,
        )
    ),
    "generator output file set mismatch",
)

# Internal reference containment and symlink rejection; accepted_source stays provenance.
expect_fail(
    "external-symlink-u32",
    lambda r: (
        (r / U32).unlink(),
        (r / U32).symlink_to(REPO / U32),
    ),
    "regular non-symlink file",
)
expect_fail(
    "internal-symlink-u32",
    lambda r: (
        (r / U32).unlink(),
        (r / U32).symlink_to(r / U33),
    ),
    "regular non-symlink file",
)

# Explanatory prose is not machine-enforced; ids/destinations/semantics are.
def edit_b01_statement(root):
    data = json.loads((root / EV).read_text(), object_pairs_hook=_reject_duplicate_keys)
    data["behavior_records"][0]["statement"] = "Inert SMT metadata (U32): edited explanatory summary only."
    (root / EV).write_text(json.dumps(data, indent=2) + "\n")


expect_pass_regenerated("prose-b01-statement-regenerated", edit_b01_statement)


def edit_b03_statement(root):
    data = json.loads((root / EV).read_text(), object_pairs_hook=_reject_duplicate_keys)
    data["behavior_records"][2]["statement"] = "Edited U34 narrative prose with no structured change."
    (root / EV).write_text(json.dumps(data, indent=2) + "\n")


expect_pass_regenerated("prose-b03-statement-regenerated", edit_b03_statement)


def edit_b07_statement(root):
    data = json.loads((root / EV).read_text(), object_pairs_hook=_reject_duplicate_keys)
    record = next(r for r in data["behavior_records"] if r["id"] == "B07")
    record["statement"] = "Edited U38 narrative prose with no structured change."
    (root / EV).write_text(json.dumps(data, indent=2) + "\n")


expect_pass_regenerated("prose-b07-statement-regenerated", edit_b07_statement)


def edit_nonregex_prose(root):
    data = json.loads((root / EV).read_text(), object_pairs_hook=_reject_duplicate_keys)
    data["api_inventory"]["non_regex_inventory"][0]["group"] = "Edited group label"
    data["api_inventory"]["non_regex_inventory"][0]["location"] = "Edited location prose"
    (root / EV).write_text(json.dumps(data, indent=2) + "\n")


expect_pass_regenerated("prose-nonregex-group-location-regenerated", edit_nonregex_prose)


def edit_i02_destination_prose(root):
    data = json.loads((root / EV).read_text(), object_pairs_hook=_reject_duplicate_keys)
    item = data["api_inventory"]["non_regex_inventory"][1]
    assert item["id"] == "I02"
    item["destination"] = "No public enum variant or payload was edited; see declaration oracle."
    (root / EV).write_text(json.dumps(data, indent=2) + "\n")


expect_pass_regenerated("prose-i02-destination-rephrased", edit_i02_destination_prose)


def edit_nochange_reason_prose(root):
    data = json.loads((root / EV).read_text(), object_pairs_hook=_reject_duplicate_keys)
    for item in data["api_inventory"]["non_regex_inventory"]:
        if item["classification"] == "no-change":
            item["destination"] = "Edited no-change explanatory reason for " + item["id"] + "."
    (root / EV).write_text(json.dumps(data, indent=2) + "\n")


expect_pass_regenerated("prose-nochange-destinations-regenerated", edit_nochange_reason_prose)
expect_fail(
    "wrong-fixed-i03-destination",
    mutate_ev(lambda d: d["api_inventory"]["non_regex_inventory"][2].__setitem__("destination", "wrong destination")),
    "non-regex inventory destination mismatch",
)
expect_fail(
    "wrong-nonregex-classification",
    mutate_ev(lambda d: d["api_inventory"]["non_regex_inventory"][1].__setitem__("classification", "addition")),
    "non-regex inventory classification mismatch",
)
expect_fail(
    "wrong-nonregex-id",
    mutate_ev(lambda d: d["api_inventory"]["non_regex_inventory"][1].__setitem__("id", "I99")),
    "non-regex inventory id mismatch",
)
expect_fail(
    "wrong-behavior-id",
    mutate_ev(lambda d: d["behavior_records"][0].__setitem__("id", "B99")),
    "behavior record id mismatch",
)
expect_fail(
    "wrong-u19-owned-move-historical-head-not-final",
    mutate_ev(lambda d: d["historical_u19"]["owned_move"].__setitem__(
        "head_revision", "4312216c1cf855edad54e21ec7da8353e7b9418e")),
    "historical_u19 mismatch",
)
expect_fail(
    "wrong-u19-borrowed-historical-head-not-final",
    mutate_ev(lambda d: d["historical_u19"]["owned_move"].__setitem__(
        "borrowed_revision", "4312216c1cf855edad54e21ec7da8353e7b9418e")),
    "historical_u19 mismatch",
)

# Canonical manifest JSON probes.
expect_fail(
    "wrong-parse-mapping",
    mutate_ev(lambda d: d["parse_status_mappings"]["pairs"][0].__setitem__("final", "Some(Unknown)")),
    "parse_status_mappings mismatch",
)
expect_fail(
    "wrong-behavior-final-output",
    mutate_ev(lambda d: d["behavior_oracle"]["final"]["outputs"].__setitem__("unsupported", "None")),
    "behavior_oracle mismatch",
)
expect_fail(
    "wrong-historical-extraction-count",
    mutate_ev(lambda d: d["historical_u31"]["extraction"]["counts"].__setitem__("raw", 294)),
    "historical_u31 mismatch",
)
expect_fail(
    "wrong-incremental-extraction-count",
    mutate_ev(lambda d: d["incremental_u36"]["extraction"]["counts"].__setitem__("production", 2)),
    "incremental_u36 mismatch",
)
expect_fail(
    "wrong-declaration-header-count",
    mutate_ev(lambda d: d["declaration_oracle"]["headers"].__setitem__("head", 146)),
    "declaration_oracle mismatch",
)
expect_fail(
    "wrong-historical-classification-total",
    mutate_ev(lambda d: d["historical_u31"]["extraction"]["classification"]["production_totals"].__setitem__("breaking", 126)),
    "historical_u31 mismatch",
)
expect_fail(
    "wrong-p245-correction",
    mutate_ev(lambda d: d["historical_u31"]["extraction"]["classification"]["corrections"][0].__setitem__("to", "addition")),
    "historical_u31 mismatch",
)
expect_fail(
    "unexpected-manifest-api-row",
    mutate_ev(lambda d: d["api_inventory"]["additive_rows"].append({
        "id": "A04", "item": "extra", "file": "karpal-verify/src/json.rs",
        "side": "+", "occurrence": 4, "classification": "addition",
        "destination": d["api_inventory"]["additive_rows"][0]["destination"],
    })),
    "unexpected API row count",
)
expect_fail(
    "wrong-api-row-classification",
    mutate_ev(lambda d: d["api_inventory"]["additive_rows"][0].__setitem__("classification", "breaking")),
    "api_inventory.additive_rows mismatch",
)
expect_fail(
    "missing-i03-derive",
    mutate_ev(lambda d: d["api_inventory"]["derives"]["traits"].remove("Default")),
    "api_inventory.derives mismatch",
)
expect_fail(
    "i03-root-reexport-claimed",
    mutate_ev(lambda d: d["api_inventory"]["derives"].__setitem__("root_reexport", True)),
    "api_inventory.derives mismatch",
)
expect_fail(
    "wrong-behavior-unit",
    mutate_ev(lambda d: d["behavior_records"][0].__setitem__("unit", "U33")),
    "behavior record unit mismatch",
)
expect_fail(
    "wrong-behavior-destination",
    mutate_ev(lambda d: d["behavior_records"][4].__setitem__("destination", "wrong destination")),
    "behavior record destination mismatch",
)
expect_fail(
    "wrong-u38-signatures-unchanged",
    mutate_ev(lambda d: d["behavior_records"][6]["structured"].__setitem__(
        "signatures_unchanged", False)),
    "behavior record structured.signatures_unchanged",
)
expect_fail(
    "wrong-u38-legacy-helper-attributed",
    mutate_ev(lambda d: d["behavior_records"][6]["structured"]["legacy_context_free_helpers"].__setitem__(
        "theorem_diagnostics", "attributed")),
    "behavior record structured.legacy_context_free_helpers.theorem_diagnostics",
)
expect_fail(
    "wrong-u38-alias-min-hex-chars",
    mutate_ev(lambda d: d["behavior_records"][6]["structured"]["alias_digest_prefix"].__setitem__(
        "min_hex_chars", 7)),
    "behavior record structured.alias_digest_prefix.min_hex_chars",
)
expect_fail(
    "wrong-u38-alias-emitted-hex-chars-type",
    mutate_ev(lambda d: d["behavior_records"][6]["structured"]["alias_digest_prefix"].__setitem__(
        "emitted_hex_chars", "16")),
    "behavior record structured.alias_digest_prefix.emitted_hex_chars has wrong type",
)
expect_fail(
    "wrong-u19-owned-move-head",
    mutate_ev(lambda d: d["historical_u19"]["owned_move"].__setitem__(
        "head_revision", d["historical_u19"]["owned_move"]["base_revision"])),
    "historical_u19 mismatch",
)
expect_fail(
    "missing-source-snapshot-reference",
    mutate_ev(lambda d: d["source_results"].pop("u33")),
    "source_results keys mismatch",
)
expect_fail(
    "production-source-scope-true",
    mutate_ev(lambda d: d["scope"].__setitem__("production_source_changes", True)),
    "scope",
)
expect_fail(
    "wrong-historical-extraction-pin",
    mutate_ev(lambda d: d["historical_u31"]["extraction"].__setitem__("sha256", "0" * 64)),
    "historical_u31 mismatch",
)

# Source-result JSON content probes (content is validated before SHA checks).
def change_u32_verdict(d):
    for entry in d:
        if entry["name"] == "smt_comment_sanitizer_removed":
            entry["verdict"] = "compile failure"
            return
    raise AssertionError("u32 target missing")


def change_u33_verdict(d):
    for entry in d:
        if entry["name"] == "json_policy_admission_ignored":
            entry["verdict"] = "survivor"
            return
    raise AssertionError("u33 target missing")


def change_u34_verdict(d):
    for entry in d:
        if entry["name"] == "theorem_map_validation_removed":
            entry["verdict"] = "control"
            return
    raise AssertionError("u34 target missing")


expect_fail("wrong-u32-verdict", lambda r: edit_json(r, U32, change_u32_verdict), "wrong verdict")
expect_fail("wrong-u33-verdict", lambda r: edit_json(r, U33, change_u33_verdict), "wrong verdict")
expect_fail("wrong-u34-verdict", lambda r: edit_json(r, U34, change_u34_verdict), "wrong verdict")
expect_fail(
    "wrong-u35-verdict",
    lambda r: edit_json(r, U35, lambda d: d["cases"][0].__setitem__("verdict", "survivor")),
    "wrong verdict",
)
expect_fail(
    "wrong-u35-required-mapping",
    lambda r: edit_json(r, U35, lambda d: d["required_mutants"].__setitem__(
        "definition_ready_set_rescanned", "classic:scan")),
    "required-mutant mapping mismatch",
)
expect_fail(
    "wrong-u35-case-evidence-category",
    lambda r: edit_json(r, U35, lambda d: d["cases"][0]["evidence"].__setitem__("a", 101)),
    "evidence mismatch",
)
expect_fail(
    "wrong-u35-totals",
    lambda r: edit_json(r, U35, lambda d: d["totals"].update(
        {"named_kills": 29, "compile_failures": 1})),
    "totals mismatch",
)
expect_fail(
    "missing-u35-case",
    lambda r: edit_json(r, U35, lambda d: d["cases"].pop()),
    "case count mismatch",
)
expect_fail(
    "wrong-u35-matched-controls",
    lambda r: edit_json(r, U35, lambda d: d["matched_controls"].__setitem__(0, "altered")),
    "matched controls mismatch",
)
expect_fail(
    "missing-portable-u32-snapshot",
    lambda r: (r / U32).unlink(),
    "missing referenced",
)
expect_fail(
    "altered-u35-snapshot-bytes",
    lambda r: (r / U35).write_bytes((r / U35).read_bytes() + b" "),
    "SHA-256 mismatch",
)
expect_fail(
    "altered-historical-oracle-bytes",
    lambda r: (r / HIST).write_bytes((r / HIST).read_bytes() + b" "),
    "SHA-256 mismatch",
)


def add_unexpected_incremental_row(d):
    d["raw"].append({
        "file": "karpal-verify/src/json.rs",
        "side": "+",
        "text": "+pub struct UnexpectedRow {",
        "occurrence": 4,
    })
    d["source"].append(dict(d["raw"][-1]))


expect_fail(
    "unexpected-incremental-extraction-row",
    lambda r: edit_json(r, INC, add_unexpected_incremental_row),
    "extraction counts mismatch",
)


def replace_incremental_row(d):
    for collection in ("raw", "source"):
        for row in d[collection]:
            if row["occurrence"] == 3:
                row["text"] = "+    pub unexpected: bool,"


expect_fail(
    "unexpected-incremental-api-vocabulary",
    lambda r: edit_json(r, INC, replace_incremental_row),
    "item does not match",
)

# Cross-root regression: the current checker must execute the selected root's
# renderer, not import a sibling renderer from the checker's own directory.
def omit_api_map_definition(root):
    path = root / "docs/plans/u36-mutations/render_evidence.py"
    text = path.read_text()
    replaced = text.replace("API_MAP_REL: _render_api_map(root, evidence),", "", 1)
    assert replaced != text
    path.write_text(replaced)


def omit_api_map_writer(root):
    path = root / "docs/plans/u36-mutations/render_evidence.py"
    text = path.read_text()
    replaced = text.replace(
        "for rel, data in docs.items():",
        "for rel, data in docs.items():\n        if rel == API_MAP_REL: continue",
        1,
    )
    assert replaced != text
    path.write_text(replaced)


expect_fail_cross_root(
    "cross-root-current-checker-generator-omits-api-definition",
    omit_api_map_definition,
    "generator output file set mismatch",
)
expect_fail_cross_root(
    "cross-root-current-checker-writer-omits-api",
    omit_api_map_writer,
    "generator output file set mismatch",
)

# Generator output mismatch probes: mutate generated output bytes only.
expect_fail(
    "stale-api-map-output",
    lambda r: (r / API_MAP).write_bytes((r / API_MAP).read_bytes() + b"\n"),
    "stale generated file mismatch",
)
expect_fail(
    "stale-ledger-output",
    lambda r: (r / LEDGER).write_bytes((r / LEDGER).read_bytes() + b" "),
    "stale generated file mismatch",
)
expect_fail(
    "missing-ledger-output",
    lambda r: (r / LEDGER).unlink(),
    "stale generated file missing",
)

# U37/U38/U39 snapshot probes: wrong verdict, removed snapshot, changed byte,
# missing entry and extra entry for each new accepted ledger.
def pop_list_snapshot_kill(rel):
    def mutate(root):
        data = json.loads((root / rel).read_text(), object_pairs_hook=_reject_duplicate_keys)
        for idx, entry in enumerate(data):
            if entry.get("verdict") == "kill":
                data.pop(idx)
                break
        else:
            raise AssertionError(f"no kill entry in {rel}")
        (root / rel).write_text(json.dumps(data, indent=2) + "\n")
    return mutate


def append_list_snapshot_extra(rel):
    def mutate(root):
        data = json.loads((root / rel).read_text(), object_pairs_hook=_reject_duplicate_keys)
        data.append({"name": "unexpected-extra-entry", "rc": 101, "verdict": "kill"})
        (root / rel).write_text(json.dumps(data, indent=2) + "\n")
    return mutate


def set_u39_snapshot_verdict(root):
    data = json.loads((root / U39).read_text(), object_pairs_hook=_reject_duplicate_keys)
    for entry in data["results"]:
        if entry.get("verdict") == "kill":
            entry["verdict"] = "survivor"
            break
    else:
        raise AssertionError("no kill entry in u39")
    (root / U39).write_text(json.dumps(data, indent=2) + "\n")


def pop_u39_snapshot_kill(root):
    data = json.loads((root / U39).read_text(), object_pairs_hook=_reject_duplicate_keys)
    for idx, entry in enumerate(data["results"]):
        if entry.get("verdict") == "kill":
            data["results"].pop(idx)
            break
    else:
        raise AssertionError("no kill entry in u39")
    (root / U39).write_text(json.dumps(data, indent=2) + "\n")


def append_u39_snapshot_extra(root):
    data = json.loads((root / U39).read_text(), object_pairs_hook=_reject_duplicate_keys)
    data["results"].append({
        "name": "unexpected-extra-entry", "verdict": "kill", "rc": 101,
        "anchor_counts": [1],
    })
    (root / U39).write_text(json.dumps(data, indent=2) + "\n")


for label, rel in (("u37", U37), ("u38", U38)):
    expect_fail(
        f"wrong-{label}-verdict",
        lambda r, rel=rel: edit_json(r, rel, lambda d: next(
            e.__setitem__("verdict", "survivor") for e in d if e.get("verdict") == "kill"
        )),
        "wrong verdict",
    )
    expect_fail(
        f"removed-{label}-snapshot",
        lambda r, rel=rel: (r / rel).unlink(),
        "missing referenced",
    )
    expect_fail(
        f"changed-{label}-snapshot-byte",
        lambda r, rel=rel: (r / rel).write_bytes((r / rel).read_bytes() + b" "),
        "SHA-256 mismatch",
    )
    expect_fail(
        f"missing-{label}-entry",
        pop_list_snapshot_kill(rel),
        "missing case identity",
    )
    expect_fail(
        f"extra-{label}-entry",
        append_list_snapshot_extra(rel),
        "unexpected case identity",
    )

expect_fail(
    "wrong-u39-verdict",
    set_u39_snapshot_verdict,
    "wrong verdict",
)
expect_fail(
    "removed-u39-snapshot",
    lambda r: (r / U39).unlink(),
    "missing referenced",
)
expect_fail(
    "changed-u39-snapshot-byte",
    lambda r: (r / U39).write_bytes((r / U39).read_bytes() + b" "),
    "SHA-256 mismatch",
)
expect_fail(
    "missing-u39-entry",
    pop_u39_snapshot_kill,
    "missing case identity",
)
expect_fail(
    "extra-u39-entry",
    append_u39_snapshot_extra,
    "unexpected case identity",
)

# Manifest source_results probes: missing source_results key, wrong hash and
# wrong accepted-source path must each fail closed and be named.
expect_fail(
    "missing-manifest-source-results-u37-key",
    mutate_ev(lambda d: d["source_results"].pop("u37")),
    "source_results keys mismatch",
)
expect_fail(
    "missing-manifest-source-results-top-level-key",
    mutate_ev(lambda d: d.pop("source_results")),
    "top-level keys mismatch",
)
for label in ("u37", "u38", "u39"):
    expect_fail(
        f"wrong-manifest-{label}-hash",
        mutate_ev(lambda d, label=label: d["source_results"][label].__setitem__("sha256", "0" * 64)),
        f"source_results.{label} mismatch",
    )
    expect_fail(
        f"wrong-manifest-{label}-accepted-source",
        mutate_ev(lambda d, label=label: d["source_results"][label].__setitem__(
            "accepted_source", "/tmp/wrong-source/results.json")),
        f"source_results.{label} mismatch",
    )

if fails:
    for failure in fails:
        print(f"FAIL {failure}", file=sys.stderr)
    print("negative_probes.py exit=1")
    sys.exit(1)
print("negative_probes.py exit=0")
