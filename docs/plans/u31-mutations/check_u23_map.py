#!/usr/bin/env python3
"""Differential checker for the cumulative U23/U31 API map and CHANGELOG.

Proves:
  * retained extraction oracle scopes (295 raw = 276 production + 19 fixture);
  * every oracle line appears in the map exactly once under a unique
    (file, side, occurrence) key, with matching text;
  * no map row is unmatched and no duplicate occurrence key exists;
  * every production/fixture row kind is classified and every destination
    resolves to exactly one current [Unreleased] CHANGELOG bullet or an
    explicit documented not-a-change reason;
  * every non-regex inventory destination resolves too, and the required
    inventory subjects are present.

Runs entirely from retained files; no git command and no /tmp dependency.
"""
from pathlib import Path
import hashlib, json, re, sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
RECORDS = HERE / "api-records.json"
MAP = REPO / "docs/plans/audit-0.10-karpal-verify-u23-map.md"
CHANGELOG = REPO / "CHANGELOG.md"

EXPECTED_INVENTORY = {
 "NR01": "Term::Arith exhaustive matches",
 "NR02": "fallible law `_in` methods",
 "NR03": "Signature require_* -> try_*",
 "NR04": "six changed bundle constructors",
 "NR05": "identity/inverse row names",
 "NR06": "law labels and counts",
 "NR07": "GPU carriers",
 "NR08": "v2 canonical digest migration",
 "NR09": "artifact writer/dry-run return-type lines (pub fn lines unchanged)",
 "NR10": "session dry_run_report return",
 "NR11": "extra parse_smt_output parameter",
 "NR12": "unit LocalProcessRunner removal",
 "NR13": "ArtifactRecord literal break",
 "NR14": "ObligationReport literal break",
 "NR15": "InvocationPlan obligation_id literal break",
 "NR16": "ExecutionResult artifact_digest_at_execution literal break",
 "NR17": "SmtOutput status/error fields literal break",
 "NR18": "`*_with_prelude` multiline signatures (pub fn line unchanged, return changed to Result)",
 "NR19": "`Certificate::from_obligation` multiline signature return changed to Result",
 "NR20": "`impl Hash for Term`",
 "NR21": "`impl Drop for Term`",
 "NR22": "iterative `Clone`/`Debug`/`PartialEq`/`Eq` for Term",
 "NR23": "actual root export: `ArtifactKind`",
 "NR24": "actual root export: command `InvocationError`/`PlanBinding`",
 "NR25": "actual root export: `Declaration`",
 "NR26": "law-marker root-export correction: root exports HasIdentity, LeftDistributes, RightDistributes, LeftAnnihilates, RightAnnihilates; HasLeftIdentity/HasRightIdentity module-only",
 "NR27": "actual root export: `ExecutionAuthority`",
 "NR28": "actual root export: `report::RowOutcome` is module-only (not root re-exported)",
 "NR29": "actual root export: `json` items are module-only except `escape_json_string` alias",
 "NR30": "actual root export: `OUTPUT_CAP`",
 "NR31": "`ExecutionRejection` is `pub(crate)` and `ObservedExecution` private (not exported API; visible via rejection_reason / TrustError::Rejected)",
 "NR32": "`CheckingInvocation` is an `ExecutionAuthority` variant",
 "NR33": "`PlanBinding` / `InvocationPlan.binding` accessor and field",
 "NR34": "`InvocationError::{NonUtf8Path, UnsupportedDriver, UnsupportedArguments}` variants",
 "NR35": "`ArtifactError::{NonUtf8Path, InvalidLayout}` variants",
 "NR36": "`TrustError::{Unbound, Rejected, Unobserved, ExecutionChanged, NotChecking}` variants and Display",
 "NR37": "JSON error/work types and variants",
 "NR38": "`LeanOutput::standalone_theorem_hits`",
 "NR39": "module-aware Lean output methods",
 "NR40": "report refusal fields",
 "NR41": "`InvalidLayout`, `UnsupportedArguments`, role grammar, `lean_in_project`, binding accessors, owned project staging and deadline behavior",
 "NR42": "Lean alias/identifier/Int/Bool/Real/Named behavior",
 "NR43": "SMT collision, Kani opaque/identifier/grouping/assumptions, per-row artifact skip",
 "NR44": "immediate `_in` validation, changed error precedence, test-only strict child traversal",
 "NR45": "`Term` Drop source-break migration (owned field move E0509)",
 "NR46": "actual root export: `SmtVerdict`",
 "NR47": "actual root export: `BackendFailure`",
 "NR48": "actual root export: `SlotCheck`, `check_slot`, `module_check`",
 "NR49": "actual root export: `SignatureError`",
 "NR50": "actual root export: `TrustError`",
 "NR51": "actual root export: `ArtifactError`",
 "NR52": "actual root export: `Parameter`, `SymbolDeclaration`",
 "NR53": "actual root export: `ArithOp`",
 "NR54": "actual root export: `ObligationError`",
 "NR55": "actual root export: `ModuleReport`, `VerificationReport`, `execute_report`, `dry_run_report`",
 "NR56": "actual root export: `Lean4`, `LeanExport`, `LeanPrelude`, `LeanTheorem`, `export_with_prelude`",
 "NR57": "actual root export: `ExecutionResultFields`",
 "NR58": "`LeanDriver` gains `Copy`",
 "NR59": "`Sort` derives `PartialOrd` and `Ord`",
 "NR60": "`InvocationError` payloads and conversions",
 "NR61": "`ArtifactError` payloads and conversions",
 "NR62": "`ObligationError`/`SignatureError` payloads and conversions",
 "NR63": "`ProofBridge::certificate` signature/return change",
 "NR64": "error Display/Error trait impls and TrustError payloads: TrustError::Invalid(ObligationError), TrustError::Mismatch { expected: String, found: Option<String> }, TrustError::ArtifactMismatch { expected: String, found: Option<String> }",
}

def die(msg):
    print(f"FAIL: {msg}", file=sys.stderr)
    print("check_u23_map.py exit=1")
    sys.exit(1)

def main():
    raw_bytes = RECORDS.read_bytes()
    sha = hashlib.sha256(raw_bytes).hexdigest()
    if sha != "e2bcbc853b7f7627f98d62edc71574d8a53db4ed6fb9134a94833ab2cc474e02":
        die(f"api-records.json sha mismatch: {sha}")
    rec = json.loads(raw_bytes)
    if (rec.get("base"), rec.get("head")) != (
        "2453b82d0eac9125e8d84b4a8eeaed97ad152477",
        "4312216c1cf855edad54e21ec7da8353e7b9418e",
    ):
        die("oracle revisions mismatch")
    raw, source, fixture = rec["raw"], rec["source"], rec["fixture"]
    if (len(raw), len(source), len(fixture)) != (295, 276, 19):
        die("oracle scope counts mismatch")
    from collections import Counter
    if Counter(r["side"] for r in raw) != {"+": 238, "-": 57}:
        die("raw side counts mismatch")
    if Counter(r["side"] for r in source) != {"+": 219, "-": 57}:
        die("source side counts mismatch")
    if Counter(r["side"] for r in fixture) != {"+": 19}:
        die("fixture side counts mismatch")

    def key(r): return (r["file"], r["side"], r["occurrence"])
    source_keys = [key(r) for r in source]
    fixture_keys = [key(r) for r in fixture]
    raw_keys = [key(r) for r in raw]
    if len(set(raw_keys)) != 295 or len(set(source_keys)) != 276 or len(set(fixture_keys)) != 19:
        die("oracle occurrence keys not unique")
    oc = {}
    for r in raw:
        fkey = (r["file"], r["side"])
        oc[fkey] = oc.get(fkey, 0) + 1
        if r["occurrence"] != oc[fkey]:
            die(f"oracle occurrence is not per file+side: {r['file']} {r['side']} got {r['occurrence']} expected {oc[fkey]}")
        if not (r["file"].startswith("karpal-verify/src/") or r["file"].startswith("karpal-verify/tests/")):
            die(f"oracle path outside karpal-verify src/tests scope: {r['file']}")
        if not re.match(r"^[+-]\s*pub ", r["text"]):
            die(f"oracle line does not match exact pub-space pattern: {r['text']!r}")
    if set(source_keys) & set(fixture_keys) or set(source_keys) | set(fixture_keys) != set(raw_keys):
        die("oracle source/fixture partition mismatch")
    oracle_by_key = {key(r): r for r in raw}

    # CHANGELOG bullets under [Unreleased]
    lines = CHANGELOG.read_text().splitlines()
    unreleased = []
    in_u = False
    for line in lines:
        if line.startswith("## [Unreleased]"):
            in_u = True; continue
        if in_u and line.startswith("## ["):
            break
        if in_u and line.startswith("- "):
            unreleased.append(line)
    if not unreleased:
        die("no [Unreleased] bullets found")

    def resolve_dest(dest):
        if dest.startswith("not-a-change:"):
            if not dest[len("not-a-change:"):].strip():
                die("empty not-a-change reason")
            return
        hits = [b for b in unreleased if dest in b]
        if len(hits) != 1:
            die(f"destination {dest!r} resolves to {len(hits)} CHANGELOG bullets")

    map_text = MAP.read_text()
    prod_rows = []
    fix_rows = []
    inv_rows = []
    for line in map_text.splitlines():
        if line.startswith("| P") and line.endswith("|"):
            cells = [c.strip() for c in line.strip("|").split("|")]
            if len(cells) != 7: die(f"bad production row shape: {line[:80]}")
            pid, file, side, occ, text, kind, dest = cells
            file = file.strip("`"); side = side.strip("`"); text = text.strip("`")
            try: occ = int(occ)
            except ValueError: die(f"bad occurrence in {pid}")
            prod_rows.append((pid, file, side, occ, text, kind, dest))
        elif line.startswith("| F") and line.endswith("|"):
            cells = [c.strip() for c in line.strip("|").split("|")]
            if len(cells) != 7: die(f"bad fixture row shape: {line[:80]}")
            fid, file, side, occ, text, kind, dest = cells
            file = file.strip("`"); side = side.strip("`"); text = text.strip("`")
            try: occ = int(occ)
            except ValueError: die(f"bad occurrence in {fid}")
            fix_rows.append((fid, file, side, occ, text, kind, dest))
        elif line.startswith("| NR"):
            cells = [c.strip() for c in line.strip("|").split("|")]
            if len(cells) != 5: die(f"bad inventory row shape: {line[:80]}")
            inv_rows.append(tuple(cells))

    if len(prod_rows) != 276: die(f"production map rows {len(prod_rows)} != 276")
    if len(fix_rows) != 19: die(f"fixture map rows {len(fix_rows)} != 19")

    seen = {}
    for p, file, side, occ, text, kind, dest in prod_rows:
        k = (file, side, occ)
        if k in seen: die(f"duplicate occurrence key {k}")
        if k not in oracle_by_key: die(f"unmatched map row {p} {k}")
        o = oracle_by_key[k]
        if (side, occ, text) != (o["side"], o["occurrence"], o["text"]):
            die(f"row {p} text/key mismatch against extraction oracle")
        if kind not in {"breaking", "addition", "not-a-change"}:
            die(f"row {p} invalid production kind {kind}")
        resolve_dest(dest)
        seen[k] = p
    for f, file, side, occ, text, kind, dest in fix_rows:
        k = (file, side, occ)
        if k in seen: die(f"duplicate occurrence key {k}")
        if k not in set(fixture_keys): die(f"unmatched fixture row {f} {k}")
        o = oracle_by_key[k]
        if text != o["text"] or side != o["side"] or occ != o["occurrence"]:
            die(f"fixture row {f} mismatch against extraction oracle")
        if kind != "test-fixture-non-api":
            die(f"fixture row {f} misclassified as {kind}")
        resolve_dest(dest)
        seen[k] = f
    if set(seen) != set(raw_keys):
        die(f"unmatched extraction lines: {len(set(raw_keys)-set(seen))}")

    # non-regex inventory checks: exact expected IDs and exact subjects
    if not inv_rows:
        die("no non-regex inventory rows")
    ids = [r[0] for r in inv_rows]
    if len(set(ids)) != len(ids):
        die("duplicate non-regex inventory ids")
    if set(ids) != set(EXPECTED_INVENTORY):
        missing = sorted(set(EXPECTED_INVENTORY) - set(ids))
        extra = sorted(set(ids) - set(EXPECTED_INVENTORY))
        die(f"non-regex inventory ID set mismatch: missing={missing} extra={extra}")
    for row in inv_rows:
        if len(row) != 5:
            die(f"bad inventory row {row[:1]}")
        nid, group, loc, cls, dest = row
        if group != EXPECTED_INVENTORY[nid]:
            die(f"{nid}: inventory subject {group!r} != {EXPECTED_INVENTORY[nid]!r}")
        if not loc.strip():
            die(f"{nid}: empty location/evidence")
        resolve_dest(dest)
    by_id = {r[0]: r for r in inv_rows}
    # Explicit destination/classification semantics for constrained rows.
    if "caller-settable plan digests" not in by_id["NR33"][4]:
        die("NR33 must resolve to PlanBinding binding-accessors bullet")
    if "ExecutionResult::output_truncated" not in by_id["NR30"][4]:
        die("NR30 OUTPUT_CAP must resolve to ExecutionResult::output_truncated bullet")
    if by_id["NR38"][3] != "breaking" or "strict bounded JSON" not in by_id["NR38"][4]:
        die("NR38 standalone_theorem_hits must be breaking and map to U27 bullet")
    raw_by_key = {key(r): r for r in source}
    def row_dest(pid):
        return next((row[6] for row in prod_rows if row[0] == pid), None)
    if "caller-settable plan digests" not in (row_dest("P033") or ""):
        die("P033 PlanBinding::module must resolve to binding-accessors bullet")
    if "strict bounded JSON" not in (row_dest("P246") or ""):
        die("P246 error_count must map to U27 malformed/transcript bullet")
    if "strict bounded JSON" not in (row_dest("P210") or ""):
        die("P210 standalone_theorem_hits must map to U27 bullet")
    for pid in ("P247", "P248", "P254", "P256"):
        row = next((r for r in prod_rows if r[0] == pid), None)
        if row is None or row[5] != "breaking" or "strict bounded JSON" not in row[6]:
            die(f"{pid} legacy attribution behavior change must be breaking and map to U27 bullet")
    for obsolete in ["`statement_digest`", "with_statement_digest", "with_artifact_digest", "with_theorem_digests"]:
        if obsolete in map_text:
            die(f"map presents obsolete {obsolete} as current API")
    # ensure the obsolete-builder correction is in CHANGELOG
    if "removed by U15" not in CHANGELOG.read_text():
        die("CHANGELOG lacks obsolete builder removal correction")

    print(f"counts raw=295 ({Counter(r['side'] for r in raw)['+']}+/{Counter(r['side'] for r in raw)['-']}-) "
          f"production=276 ({Counter(r['side'] for r in source)['+']}+/{Counter(r['side'] for r in source)['-']}-) "
          f"fixture=19")
    print(f"destination checks: {len(prod_rows)+len(fix_rows)} mapped rows + {len(inv_rows)} non-regex inventory entries resolved")
    print("unmatched diff lines: 0; duplicate occurrence keys: 0")
    print("check_u23_map.py exit=0")

if __name__ == "__main__":
    main()
