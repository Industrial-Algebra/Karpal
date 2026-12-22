#!/usr/bin/env python3
"""Deterministically render the two U36 Markdown documents from evidence.json.

The canonical manifest and its SHA-pinned referenced artifacts are the only
inputs.  No Markdown file is parsed and no provenance beyond the referenced
JSON artifacts is used.  The checker imports ``generate_documents`` and
compares the produced bytes with the committed generated files.
"""
from pathlib import Path
import argparse
import hashlib
import json
import stat

HERE = Path(__file__).resolve().parent
DEFAULT_ROOT = HERE.parents[2]

API_MAP_REL = "docs/plans/audit-0.10-karpal-verify-u36-api-map.md"
LEDGER_REL = "docs/plans/audit-0.10-karpal-verify-u36-mutation-ledger.md"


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


def _safe_internal_file(root, rel, label):
    root_path = Path(root)
    p = Path(rel)
    if p.is_absolute() or ".." in p.parts or str(p) in ("", "."):
        raise ValueError(f"unsafe relative path for {label}: {rel!r}")
    full = root_path / p
    try:
        st = full.lstat()
    except FileNotFoundError as exc:
        raise FileNotFoundError(f"missing referenced {label}: {rel}") from exc
    if not stat.S_ISREG(st.st_mode):
        raise ValueError(f"referenced {label} must be a regular non-symlink file: {rel}")
    root_resolved = root_path.resolve()
    resolved = full.resolve(strict=True)
    if resolved != root_resolved and root_resolved not in resolved.parents:
        raise ValueError(f"referenced {label} escapes root: {rel}")
    return full


def _load(root, rel):
    full = _safe_internal_file(root, rel, "evidence artifact")
    return strict_json_loads(full.read_bytes(), rel)


def _load_pinned(root, rel, pinned_sha, label):
    if not isinstance(pinned_sha, str) or len(pinned_sha) != 64:
        raise ValueError(f"invalid manifest SHA-256 pin for {label}: {pinned_sha!r}")
    full = _safe_internal_file(root, rel, label)
    raw = full.read_bytes()
    data = strict_json_loads(raw, rel)
    actual_sha = hashlib.sha256(raw).hexdigest()
    if actual_sha != pinned_sha:
        raise ValueError(
            f"{label} SHA-256 mismatch: {actual_sha} != manifest pin {pinned_sha}"
        )
    return data


def _extraction_counts(data):
    raw = data["raw"]
    source = data["source"]
    fixture = data["fixture"]
    return {
        "raw": len(raw),
        "production": len(source),
        "fixture": len(fixture),
        "raw_by_side": {side: sum(1 for r in raw if r["side"] == side) for side in ("+", "-")},
        "production_by_side": {side: sum(1 for r in source if r["side"] == side) for side in ("+", "-")},
        "fixture_by_side": {side: sum(1 for r in fixture if r["side"] == side) for side in ("+", "-")},
    }


def _load_extraction(root, section, label):
    ext = section["extraction"]
    data = _load_pinned(root, ext["path"], ext["sha256"], f"{label} extraction")
    if not isinstance(data, dict) or set(data.keys()) != {"base", "head", "raw", "source", "fixture"}:
        raise ValueError(f"{label} extraction JSON keys mismatch")
    if data["base"] != section["base"] or data["head"] != section["head"]:
        raise ValueError(f"{label} extraction base/head mismatch manifest")
    for key in ("raw", "source", "fixture"):
        if not isinstance(data[key], list):
            raise ValueError(f"{label} extraction {key} must be a list")
    counts = _extraction_counts(data)
    if counts != ext["counts"]:
        raise ValueError(f"{label} extraction counts mismatch manifest")
    return data, counts


def _historical_corrections(hist, hist_data):
    rows_by_key = {
        (row["file"], row["side"], row["occurrence"]): row
        for row in hist_data["raw"]
    }
    corrections = []
    for correction in hist["extraction"]["classification"]["corrections"]:
        key = (correction["file"], correction["side"], correction["occurrence"])
        row = rows_by_key.get(key)
        if row is None:
            raise ValueError(
                f"historical correction {correction['row_id']} selector missing from extraction rows"
            )
        if "parse_smt_status" not in row.get("text", ""):
            raise ValueError(
                f"historical correction {correction['row_id']} does not select parse_smt_status row"
            )
        corrections.append((correction, row))
    return corrections


def _load_declaration(root, decl):
    data = _load_pinned(root, decl["result_path"], decl["result_sha256"], "declaration oracle result")
    if not isinstance(data, dict):
        raise ValueError("declaration oracle result must be a JSON object")
    for key in ("files", "headers", "continuation_mutation_control"):
        if data.get(key) != decl[key]:
            raise ValueError(f"declaration oracle result {key} mismatch manifest")
    return data


def _load_behavior(root, behavior):
    data = _load_pinned(root, behavior["result_path"], behavior["result_sha256"], "behavior oracle result")
    if not isinstance(data, dict):
        raise ValueError("behavior oracle result must be a JSON object")
    for key in (
        "function", "signature", "signature_unchanged", "inputs",
        "base", "historical_map_head", "final",
    ):
        if data.get(key) != behavior[key]:
            raise ValueError(f"behavior oracle result {key} mismatch manifest")
    return data


def _behavior_mapping_rows(behavior_data, mappings):
    rows = []
    for pair in mappings["pairs"]:
        label = pair["label"]
        if (
            label not in behavior_data["inputs"]
            or label not in behavior_data["base"]["outputs"]
            or label not in behavior_data["final"]["outputs"]
        ):
            raise ValueError(f"parse-status mapping {label} missing from behavior oracle result")
        row = {
            "label": label,
            "input": behavior_data["inputs"][label],
            "base": behavior_data["base"]["outputs"][label],
            "final": behavior_data["final"]["outputs"][label],
        }
        if (
            row["input"] != pair["input"]
            or row["base"] != pair["base"]
            or row["final"] != pair["final"]
        ):
            raise ValueError(f"parse-status mapping {label} mismatch behavior oracle result")
        rows.append(row)
    return rows


def _cell(value):
    return str(value).replace("|", "\\|").replace("\n", " ")


def _evidence_text(evidence):
    order = ("o", "a", "allocation_work")
    parts = [f"{key}={evidence[key]}" for key in order if key in evidence]
    return ", ".join(parts)


def _u35_category(evidence):
    if evidence.get("a") == 101:
        return "allocation"
    if evidence.get("o") == 101:
        return "operation-only"
    if evidence.get("allocation_work") == 101:
        return "output-oracle"
    raise ValueError(f"unclassified U35 evidence: {evidence!r}")


def _list_counts(entries):
    controls = [entry for entry in entries if entry["verdict"] == "control"]
    kills = [entry for entry in entries if entry["verdict"] == "kill"]
    compiles = [
        entry for entry in entries
        if entry["verdict"] in ("compile failure", "compile_failure", "compile error")
    ]
    survivors = [entry for entry in entries if entry["verdict"] == "survivor"]
    return controls, kills, compiles, survivors


def _render_api_map(root, evidence):
    hist = evidence["historical_u31"]
    hist_ext = hist["extraction"]
    hist_data, hist_counts = _load_extraction(root, hist, "historical")
    hist_corrections = _historical_corrections(hist, hist_data)
    hist_totals = hist_ext["classification"]["production_totals"]
    inc = evidence["incremental_u36"]
    inc_ext = inc["extraction"]
    inc_records, inc_counts = _load_extraction(root, inc, "incremental")
    inc_totals = inc_ext["production_totals"]
    decl = evidence["declaration_oracle"]
    decl_data = _load_declaration(root, decl)
    decl_headers = decl_data["headers"]
    decl_files = decl_data["files"]
    control = decl_data["continuation_mutation_control"]
    inc40 = evidence["incremental_u40"]
    inc40_ext = inc40["extraction"]
    inc40_records, inc40_counts = _load_extraction(root, inc40, "incremental_u40")
    inc40_totals = inc40_ext["production_totals"]
    decl40 = evidence["declaration_oracle_u40"]
    decl40_data = _load_declaration(root, decl40)
    decl40_headers = decl40_data["headers"]
    decl40_files = decl40_data["files"]
    control40 = decl40_data["continuation_mutation_control"]
    behavior = evidence["behavior_oracle"]
    behavior_data = _load_behavior(root, behavior)
    mappings = evidence["parse_status_mappings"]
    mapping_rows = _behavior_mapping_rows(behavior_data, mappings)
    api = evidence["api_inventory"]
    records = evidence["behavior_records"]
    u19 = evidence["historical_u19"]

    lines = []
    lines.append("# U36/U40 — final incremental API and behavior/evidence map")
    lines.append("")
    lines.append(
        "Schema `u36-evidence/2` extends the canonical U36 manifest with the accepted R7 "
        "U37–U39 mutation snapshots and the U40 incremental extraction; this generated "
        "document combines the historical U36 extraction with the U40 range since the U36 "
        "manifest head."
    )
    lines.append("")
    lines.append(
        f"Incremental U36 range base `{inc['base']}` → head `{inc['head']}`."
    )
    lines.append(
        f"Historical cumulative map: `{hist['map_path']}` (base `{hist['base']}` → head `{hist['head']}`). "
        f"Its retained extraction byte oracle `{hist_ext['path']}` (SHA-256 `{hist_ext['sha256']}`) "
        f"and all {hist_counts['raw']}/{hist_counts['production']}/{hist_counts['fixture']} "
        "occurrence-keyed rows are preserved. R6 #7 corrects only P245/P251 in that historical map: "
        "`parse_smt_status` is a behavior-only breaking change, not `not-a-change`; production "
        f"classification totals become addition {hist_totals['addition']}, breaking {hist_totals['breaking']}, "
        f"not-a-change {hist_totals['not-a-change']}."
    )
    lines.append("")
    lines.append("## Extraction (fresh clone)")
    lines.append("")
    lines.append(
        f"Command/scope: `git diff --unified=0 {inc['base']} {inc['head']} -- karpal-verify/src karpal-verify/tests`, "
        "selecting changed lines matching exactly `^[+-]\\s*pub `, occurrence counted per `(file, side)`. "
        "Reproduce with `docs/plans/u36-mutations/extract_api.py` (fresh disposable clone under "
        f"`target/u36-mutations`); retained records: `{inc_ext['path']}` (SHA-256 `{inc_ext['sha256']}`)."
    )
    lines.append("")
    lines.append(
        f"Separate complete-declaration oracle: `{decl['script']}` extracts every complete public function "
        "declaration header (`pub fn`, including `const`/`unsafe`/`async`/`extern` qualifiers, generics, "
        "parameters, return type and `where` clauses across continuation lines) from both revisions in a "
        "fresh clone for the seven changed production files and compares them exactly. It checked "
        f"{decl_headers['head']} headers ({', '.join(str(decl_headers['per_file'][f]) for f in decl_files)}) "
        f"with {decl_headers['changed']} changed. This is a separate oracle, not the `^[+-]\\s*pub ` regex line "
        "extraction; a continuation-line header edit is invisible to the regex but is caught by the "
        f"complete-declaration comparison (control detected={control['detected']}, regex matches="
        f"{control['pub_line_regex_matches']}, anchor `{control['anchor_file']}::{control['anchor_function']}`)."
    )
    lines.append("")
    lines.append("### Counts")
    lines.append("")
    raw_side = inc_counts["raw_by_side"]
    prod_side = inc_counts["production_by_side"]
    lines.append(
        f"- Raw `pub`-line diff: **{inc_counts['raw']} = {raw_side['+']} additions + {raw_side['-']} removals** (1 file)."
    )
    lines.append(
        f"- Production-source-only scope (`karpal-verify/src`): **{inc_counts['production']} = "
        f"{prod_side['+']} additions + {prod_side['-']} removals**."
    )
    lines.append(f"- Test/fixture scope (`karpal-verify/tests`): **{inc_counts['fixture']}**.")
    lines.append(
        f"- Production classification: **addition {inc_totals['addition']}**, "
        f"**breaking {inc_totals['breaking']}**, **not-a-change {inc_totals['not-a-change']}**."
    )
    lines.append(
        f"- Production rows were extracted, not assumed zero: all **{inc_counts['production']}** production "
        "rows are new public items in `json.rs` and are mapped below. There are "
        f"**{inc_counts['fixture']}** fixture rows and **0** unexpected production API rows."
    )
    lines.append("")
    lines.append(f"## Production source rows ({inc_counts['production']})")
    lines.append("")
    lines.append("| key | file | side | occ | line | kind | destination |")
    lines.append("|---|---|---|---:|---|---|---|")
    row_by_key = {
        (row["file"], row["side"], row["occurrence"]): row
        for row in inc_records["source"]
    }
    for additive in api["additive_rows"]:
        key = (additive["file"], additive["side"], additive["occurrence"])
        row = row_by_key[key]
        lines.append(
            f"| {additive['id']} | `{additive['file']}` | `{additive['side']}` | "
            f"{additive['occurrence']} | `{_cell(row['text'])}` | {additive['classification']} | "
            f"{_cell(additive['destination'])} |"
        )
    derives = api["derives"]
    lines.append("")
    lines.append(
        "`karpal_verify::json::JsonTranscriptPolicy` is a new public module-level type with public fields "
        "`admission` and `error_marker` and derives "
        f"`{', '.join(derives['traits'])}`; it is additive and "
        f"{'is' if derives['root_reexport'] else 'is not'} re-exported at the crate root. "
        f"All {len(api['additive_rows'])} rows resolve to the single current `[Unreleased]` bullet "
        f"**{derives['destination']}**."
    )
    lines.append("")
    lines.append("## U40 incremental extraction and declaration oracle")
    lines.append("")
    lines.append(
        f"U40 incremental range base `{inc40['base']}` → head `{inc40['head']}` "
        "(since the U36 manifest head; contains U36 R2, U37, U38 and U39). "
        "Reproduce with `docs/plans/u36-mutations/extract_api.py --base "
        f"{inc40['base']} --head {inc40['head']} --retained {inc40_ext['path']}`; retained records: "
        f"`{inc40_ext['path']}` (SHA-256 `{inc40_ext['sha256']}`)."
    )
    lines.append("")
    raw40_side = inc40_counts["raw_by_side"]
    prod40_side = inc40_counts["production_by_side"]
    lines.append(
        f"- Raw `pub`-line diff: **{inc40_counts['raw']} = {raw40_side['+']} additions + {raw40_side['-']} removals**."
    )
    lines.append(
        f"- Production-source-only scope (`karpal-verify/src`): **{inc40_counts['production']} = "
        f"{prod40_side['+']} additions + {prod40_side['-']} removals**."
    )
    lines.append(f"- Test/fixture scope (`karpal-verify/tests`): **{inc40_counts['fixture']}**.")
    lines.append(
        f"- Production classification: **addition {inc40_totals['addition']}**, "
        f"**breaking {inc40_totals['breaking']}**, **not-a-change {inc40_totals['not-a-change']}**."
    )
    lines.append(
        "- Additive production API rows: **0**. U37 and U38 changed production behavior "
        "(`Sort::Named` SMT semantics in `smt.rs`; source-aware Lean diagnostic attribution "
        "in `runner.rs`/`report.rs`) without new public `pub` lines; U39 did not change "
        "production code outside `cfg(test)` gating."
    )
    if inc40_counts["production"] == 0:
        lines.append(
            "- There are no production source rows to map for `incremental_u40`; all "
            f"**{inc40_counts['raw']}** extracted rows are fixture/test-scope public items listed "
            "below exactly as extracted."
        )
    lines.append("")
    lines.append("### U40 exact extracted rows")
    lines.append("")
    lines.append("| # | file | side | occ | line |")
    lines.append("|---:|---|---|---:|---|")
    for idx, row in enumerate(inc40_records["raw"], 1):
        lines.append(
            f"| {idx} | `{row['file']}` | `{row['side']}` | {row['occurrence']} | "
            f"`{_cell(row['text'])}` |"
        )
    lines.append("")
    lines.append(
        f"U40 complete-declaration oracle: `{decl40['script']}` checked "
        f"**{decl40_headers['head']} headers** ({', '.join(str(decl40_headers['per_file'][f]) for f in decl40_files)}) "
        f"across the eight changed production files with **{decl40_headers['changed']} changed** "
        f"(base {decl40_headers['base']} / head {decl40_headers['head']}); continuation mutation "
        f"control detected={control40['detected']}, regex matches={control40['pub_line_regex_matches']}, "
        f"anchor `{control40['anchor_file']}::{control40['anchor_function']}`. Retained result: "
        f"`{decl40['result_path']}` (SHA-256 `{decl40['result_sha256']}`)."
    )
    lines.append("")
    lines.append("## U36 non-regex API inventory (multiline signatures, variants/payloads, trait impls, root exports)")
    lines.append("")
    lines.append(
        f"Scope: retained U36 inventory for the incremental U36 range `{inc['base']}` → `{inc['head']}`; "
        "these rows are U36 records, not U40 statements. The public re-export conclusion below is unchanged."
    )
    lines.append("")
    lines.append("| id | group | location / evidence | classification | destination / reason |")
    lines.append("|---|---|---|---|---|")
    for item in api["non_regex_inventory"]:
        lines.append(
            f"| {item['id']} | {_cell(item['group'])} | {_cell(item['location'])} | "
            f"{item['classification']} | {_cell(item['destination'])} |"
        )
    lines.append("")
    lines.append("## Behavior-only changes (no new `pub` line except A01–A03)")
    lines.append("")
    lines.append("| id | unit | behavior statement | destination |")
    lines.append("|---|---|---|---|")
    for record in records:
        lines.append(
            f"| {record['id']} | {record['unit']} | {_cell(record['statement'])} | "
            f"{_cell(record['destination'])} |"
        )
    lines.append("")
    lines.append("## Parse-status behavior oracle and migration")
    lines.append("")
    lines.append(
        f"Oracle script: `{behavior['script']}`; function `{behavior_data['signature']}`; "
        f"signature unchanged `{str(behavior_data['signature_unchanged']).lower()}`. "
        f"Migration record identifier: **{mappings['migration_id']}**."
    )
    lines.append("")
    lines.append("| label | input | base `" + behavior_data["base"]["revision"] + "` | final `" + behavior_data["final"]["revision"] + "` |")
    lines.append("|---|---|---|---|")
    for pair in mapping_rows:
        lines.append(
            f"| {pair['label']} | `{json.dumps(pair['input'])}` | `{pair['base']}` | `{pair['final']}` |"
        )
    lines.append("")
    lines.append(
        f"Historical map head `{behavior_data['historical_map_head']['revision']}` has outputs "
        f"`multi={behavior_data['historical_map_head']['outputs']['multi']}`, "
        f"`unsupported={behavior_data['historical_map_head']['outputs']['unsupported']}`; "
        "base and final output mappings above are exact."
    )
    lines.append("")
    lines.append("## Migrations")
    lines.append("")
    lines.append(
        "- **No migration for internal/private helpers:** U32/U34/U35 helpers and the U33 decoder/identity "
        "helpers are internal (`pub(crate)`, `pub(super)` or private); existing public signatures remain "
        f"unchanged, proved by the complete-declaration oracle's {decl_headers['head']} unchanged public "
        "function headers (0 changed) across the seven changed production files; separate from the "
        "extractor's three additive `JsonTranscriptPolicy` rows."
    )
    lines.append(
        "- **`parse_smt_status` is the explicit behavior-only migration:** the signature "
        f"`{behavior_data['signature']}` is unchanged, but callers requiring "
        "base's last-status-wins behavior or rejection of `unsupported` must adjust to current "
        "`parse_smt_output` semantics. Exact input/output mapping: "
        + "; ".join(
            f"`parse_smt_status({json.dumps(pair['input'])})`: base `{pair['base']}` → final HEAD `{pair['final']}`"
            for pair in mapping_rows
        )
        + ". No new public parser signature is introduced."
    )
    lines.append(
        "- **Additive U33 type:** `json::JsonTranscriptPolicy` is new and module-level; existing public "
        "callers need no struct/enum migration, and no root re-export is added."
    )
    lines.append(
        "- **No production source or test behavior changes:** U36 is documentation/evidence only; "
        "U32–U35 behavior is already fixed and no external prover is run by U36."
    )
    lines.append("")
    lines.append("## Historical boundary records")
    lines.append("")
    lines.append(
        f"- **Historical U31 extraction:** `{hist_ext['path']}` SHA-256 `{hist_ext['sha256']}`, base "
        f"`{hist['base']}` → head `{hist['head']}`, counts raw {hist_counts['raw']} / production "
        f"{hist_counts['production']} / fixture {hist_counts['fixture']}; preserved byte-identically. "
        "Corrected rows: "
        + ", ".join(
            f"{corr['row_id']} (`{corr['file']}` `{corr['side']}` occ {corr['occurrence']}, "
            f"`{_cell(row['text'])}`) {corr['from']} → {corr['to']} via {corr['migration_id']}"
            for corr, row in hist_corrections
        )
        + "."
    )
    lines.append(
        f"- **Historical U19 record:** corrected {u19['correction']['named_kills']} named + "
        f"{u19['correction']['aborts']} aborts + {u19['correction']['compile_failures']} compile + "
        f"{u19['correction']['survivors']} survivors of {u19['correction']['total_mutants']}, abort signal "
        f"`{u19['abort_signal']}`. Owned-move oracle: base `{u19['owned_move']['base_revision']}` "
        f"rc {u19['owned_move']['base_rc']}; {u19['owned_move_reference']} "
        f"`{u19['owned_move']['head_revision']}` rc {u19['owned_move']['head_rc']} "
        f"`{u19['owned_move']['head_error']}`; borrowed-field control at "
        f"`{u19['owned_move']['borrowed_revision']}` rc {u19['owned_move']['borrowed_rc']} "
        f"stdout exactly `{u19['owned_move']['borrowed_stdout']}`."
    )
    lines.append("")
    return "\n".join(lines)


def _render_ledger(root, evidence):
    hist = evidence["historical_u31"]
    hist_ext = hist["extraction"]
    hist_data, hist_counts = _load_extraction(root, hist, "historical")
    hist_corrections = _historical_corrections(hist, hist_data)
    inc = evidence["incremental_u36"]
    inc_ext = inc["extraction"]
    inc_records, inc_counts = _load_extraction(root, inc, "incremental")
    inc40 = evidence["incremental_u40"]
    inc40_ext = inc40["extraction"]
    _, inc40_counts = _load_extraction(root, inc40, "incremental_u40")
    decl40 = evidence["declaration_oracle_u40"]
    decl40_data = _load_declaration(root, decl40)
    u19 = evidence["historical_u19"]
    source_results = evidence["source_results"]
    behavior_by_id = {record["id"]: record for record in evidence["behavior_records"]}

    all_units = ("u32", "u33", "u34", "u35", "u37", "u38", "u39")
    snapshots = {}
    for key in all_units:
        meta = source_results[key]
        snapshots[key] = _load_pinned(
            root, meta["path"], meta["sha256"], f"source results snapshot {key}"
        )

    unit_totals = {}
    lines = []
    lines.append("# U36/U40 — consolidated mutation ledger")
    lines.append("")
    lines.append(
        "Unit of `docs/plans/audit-0.10-karpal-verify-u36-r2.md` (R6 #7), extended by "
        "`docs/plans/audit-0.10-karpal-verify-u40.md` to schema `u36-evidence/2` with U37–U39. "
        "The sole canonical manifest is "
        "`docs/plans/u36-mutations/evidence.json`; the seven portable source snapshots are cited there by "
        "SHA-256 and are byte-identical to the accepted orchestrator ledgers. Case identities, verdicts, "
        "controls, required mappings, per-case evidence, category membership and totals below are recomputed "
        "from those snapshots by `render_evidence.py` and validated by `check_u36_evidence.py`."
    )
    lines.append("")
    lines.append("## Exact unit ledgers")
    lines.append("")
    lines.append("| Unit | Accepted source | Portable snapshot | SHA-256 | Named kills | Compile failures | Survivors | Notes |")
    lines.append("|---|---|---|---|---:|---:|---:|---|")

    # Collect per-unit data first for recomputed summary.
    per_unit = {}
    for key in all_units:
        data = snapshots[key]
        if key == "u35":
            cases = data["cases"]
            named = sum(1 for c in cases if c["verdict"] == "kill")
            compiles = sum(1 for c in cases if c["verdict"] in ("compile failure", "compile_failure"))
            survivors = sum(1 for c in cases if c["verdict"] == "survivor")
            counts = {
                "named": named,
                "compile": compiles,
                "survivors": survivors,
                "controls": len(data["matched_controls"]),
                "cases": cases,
            }
        else:
            entries = data["results"] if key == "u39" else data
            controls, kills, compiles, survivors = _list_counts(entries)
            counts = {
                "named": len(kills),
                "compile": len(compiles),
                "survivors": len(survivors),
                "controls": len(controls),
                "kills": kills,
                "control_names": [c["name"] for c in controls],
            }
        per_unit[key] = counts

    total_named = sum(per_unit[k]["named"] for k in all_units)
    total_compile = sum(per_unit[k]["compile"] for k in all_units)
    total_survivors = sum(per_unit[k]["survivors"] for k in all_units)

    for key in all_units:
        meta = source_results[key]
        counts = per_unit[key]
        behavior = behavior_by_id[meta["behavior_id"]]
        if key == "u35":
            note = (
                f"{counts['named']} named kills; {counts['compile']} compile failures; "
                f"{counts['survivors']} survivors; {len(snapshots[key]['required_mutants'])} required "
                f"mutants mapped; {counts['controls']} matched controls; behavior {meta['behavior_id']} "
                f"({behavior['destination']})."
            )
        elif key == "u39":
            note = (
                f"{counts['named']} named kills; {counts['compile']} compile failures; "
                f"{counts['survivors']} survivors; {counts['controls']} matched controls; behavior "
                f"{meta['behavior_id']} ({behavior['destination']})."
            )
        else:
            note = (
                f"All {counts['named']} listed below; {counts['controls']} matched controls green; "
                f"behavior {meta['behavior_id']} ({behavior['destination']})."
            )
        lines.append(
            f"| {meta['unit']} | `{meta['accepted_source']}` | `{meta['path']}` | `{meta['sha256']}` | "
            f"{counts['named']} | {counts['compile']} | {counts['survivors']} | {_cell(note)} |"
        )
    lines.append(
        f"| **Total** | — | — | — | **{total_named}** | **{total_compile}** | **{total_survivors}** | "
        f"**{total_named} named kills / {total_compile} compile failures / {total_survivors} survivors** |"
    )
    lines.append("")
    lines.append(
        f"Compile failures and probe errors are not named kills; none are counted here. "
        f"Recomputed across U32–U35 and U37–U39: {total_named} named kills, "
        f"{total_compile} compile failures and {total_survivors} survivors."
    )
    lines.append("")

    for key in ("u32", "u33", "u34", "u37", "u38"):
        meta = source_results[key]
        counts = per_unit[key]
        data = snapshots[key]
        lines.append(
            f"## {meta['unit']} — {counts['named']} kills / {counts['compile']} compile failures / {counts['survivors']} survivors"
        )
        lines.append("")
        controls = [entry for entry in data if entry["verdict"] == "control"]
        lines.append(
            f"Source `{meta['accepted_source']}`; portable snapshot `{meta['path']}` (SHA-256 `{meta['sha256']}`). "
            "Matched controls green: "
            + ", ".join(f"`{c['name']}`" for c in controls)
            + " (all rc 0)."
        )
        lines.append("")
        lines.append("| Mutant | rc | Classification |")
        lines.append("|---|---:|---|")
        for entry in counts["kills"]:
            lines.append(f"| `{entry['name']}` | {entry['rc']} | named kill |")
        lines.append("")

    # U35
    meta = source_results["u35"]
    counts = per_unit["u35"]
    data = snapshots["u35"]
    lines.append(
        f"## U35 — {counts['named']} named kills / {counts['compile']} compile failures / {counts['survivors']} survivors"
    )
    lines.append("")
    lines.append(
        f"Source `{meta['accepted_source']}`; portable snapshot `{meta['path']}` (SHA-256 `{meta['sha256']}`). "
        "Matched controls: " + ", ".join(f"`{control}`" for control in data["matched_controls"]) + "."
    )
    lines.append("")
    lines.append("### Required-mutant mapping (all six present)")
    lines.append("")
    lines.append("| Required mutant | Case | Evidence |")
    lines.append("|---|---|---|")
    evidence_by_case = {case["name"]: case["evidence"] for case in data["cases"]}
    for required, case_name in data["required_mutants"].items():
        lines.append(
            f"| `{required}` | `{case_name}` | `{_evidence_text(evidence_by_case[case_name])}` |"
        )
    lines.append("")
    lines.append("### All U35 cases")
    lines.append("")
    lines.append("| Case | Verdict | Evidence | Category |")
    lines.append("|---|---|---|---|")
    for case in data["cases"]:
        lines.append(
            f"| `{case['name']}` | {case['verdict']} | `{_evidence_text(case['evidence'])}` | "
            f"{_u35_category(case['evidence'])} |"
        )
    lines.append("")
    lines.append("### Distinction: operation-only shallow-copy/rescan kills versus allocation kills")
    lines.append("")
    operation = []
    allocation = []
    output = []
    for case in data["cases"]:
        category = _u35_category(case["evidence"])
        rendered = f"`{case['name']}` ({_evidence_text(case['evidence'])})"
        if category == "operation-only":
            operation.append(rendered)
        elif category == "allocation":
            allocation.append(rendered)
        else:
            output.append(rendered)
    lines.append(
        f"- **Operation-only kills ({len(operation)}), with no allocation failure required:** "
        + ", ".join(operation)
        + ". These are killed by operation/candidate/adjacency counters or deterministic behavior without claiming allocation failures."
    )
    lines.append(
        f"- **Allocation kills ({len(allocation)}):** "
        + ", ".join(allocation)
        + ". Shallow-copy/rescan representation kills are not required to fail allocation."
    )
    lines.append(
        f"- **Output/byte-oracle kills ({len(output)}):** "
        + ", ".join(output)
        + ", killed for changed source/output, not counted as an allocation-counter failure."
    )
    lines.append("")
    lines.append(
        f"The {len(operation)} operation-only + {len(allocation)} allocation + {len(output)} output-oracle = "
        f"**{len(operation) + len(allocation) + len(output)} named kills**; compile failures "
        f"**{counts['compile']}**, survivors **{counts['survivors']}**."
    )
    lines.append("")
    u39_meta = source_results["u39"]
    u39_counts = per_unit["u39"]
    lines.append(
        f"## U39 — {u39_counts['named']} named kills / {u39_counts['compile']} compile failures / {u39_counts['survivors']} survivors"
    )
    lines.append("")
    lines.append(
        f"Source `{u39_meta['accepted_source']}`; portable snapshot `{u39_meta['path']}` (SHA-256 `{u39_meta['sha256']}`). "
        "Matched controls green: "
        + ", ".join(f"`{name}`" for name in u39_counts["control_names"])
        + " (all rc 0)."
    )
    lines.append("")
    lines.append(
        "U39 closed at achieved scope by operator decision and **did not meet its zero-P1/P2 gate**; "
        "the failed-read class carries recorded residuals R1–R7 in "
        "`docs/plans/audit-0.10-karpal-verify-u39.md`. This snapshot records the accepted mutation "
        "ledger only and does not soften that outcome."
    )
    lines.append("")
    lines.append("| Mutant | Class | Path | rc | Classification |")
    lines.append("|---|---|---|---:|---|")
    for entry in u39_counts["kills"]:
        lines.append(
            f"| `{entry['name']}` | {entry.get('class', '')} | `{entry.get('path', '')}` | "
            f"{entry.get('rc')} | named kill |"
        )
    lines.append("")
    lines.append("## Totals and historical boundary")
    lines.append("")
    lines.append(
        f"- **U32 {per_unit['u32']['named']} + U33 {per_unit['u33']['named']} + U34 {per_unit['u34']['named']} "
        f"+ U35 {per_unit['u35']['named']} + U37 {per_unit['u37']['named']} + U38 {per_unit['u38']['named']} "
        f"+ U39 {per_unit['u39']['named']} = {total_named} named kills / {total_compile} compile failures / "
        f"{total_survivors} survivors.**"
    )
    lines.append(
        f"- Historical U31 extraction `{hist_ext['path']}` SHA-256 `{hist_ext['sha256']}` is preserved "
        f"byte-identically (base `{hist['base']}` → head `{hist['head']}`; raw {hist_counts['raw']} / "
        f"production {hist_counts['production']} / fixture {hist_counts['fixture']}); "
        f"{'/'.join(correction['row_id'] for correction, _ in hist_corrections)} are corrected from "
        "`not-a-change` to behavior-only `breaking` and production totals become "
        f"addition {hist_ext['classification']['production_totals']['addition']}, breaking "
        f"{hist_ext['classification']['production_totals']['breaking']}, not-a-change "
        f"{hist_ext['classification']['production_totals']['not-a-change']}."
    )
    lines.append(
        f"- Historical U19 record: corrected {u19['correction']['named_kills']} named + "
        f"{u19['correction']['aborts']} aborts + {u19['correction']['compile_failures']} compile + "
        f"{u19['correction']['survivors']} survivors + {u19['correction']['anchor_misses']} anchor misses of "
        f"{u19['correction']['total_mutants']} (`{u19['abort_signal']}`). Owned-move oracle: base "
        f"`{u19['owned_move']['base_revision']}` rc {u19['owned_move']['base_rc']}; "
        f"{u19['owned_move_reference']} `{u19['owned_move']['head_revision']}` rc "
        f"{u19['owned_move']['head_rc']} `{u19['owned_move']['head_error']}`; borrowed-field control at "
        f"`{u19['owned_move']['borrowed_revision']}` rc "
        f"{u19['owned_move']['borrowed_rc']} with stdout exactly `{u19['owned_move']['borrowed_stdout']}`."
    )
    lines.append(
        f"- Incremental U36 extraction `{inc_ext['path']}` SHA-256 `{inc_ext['sha256']}` "
        f"(base `{inc['base']}` → final code HEAD `{inc['head']}`) has raw "
        f"{inc_counts['raw']} / production {inc_counts['production']} / fixture "
        f"{inc_counts['fixture']}, all additive A01–A03 `json::JsonTranscriptPolicy` rows; "
        "no production source or test behavior changes are made by U36."
    )
    lines.append(
        f"- Incremental U40 extraction `{inc40_ext['path']}` SHA-256 `{inc40_ext['sha256']}` "
        f"(base `{inc40['base']}` → head `{inc40['head']}`) has raw {inc40_counts['raw']} / "
        f"production {inc40_counts['production']} / fixture {inc40_counts['fixture']}, with "
        f"{inc40_ext['production_totals']['addition']} production additions and no changed public "
        f"production lines; U40 complete-declaration oracle checked "
        f"{decl40_data['headers']['head']}/{decl40_data['headers']['base']} headers with "
        f"{decl40_data['headers']['changed']} changed across the eight changed production files."
    )
    lines.append("")
    return "\n".join(lines)


def generate_documents(root):
    root = Path(root)
    evidence = _load(root, "docs/plans/u36-mutations/evidence.json")
    docs = {
        API_MAP_REL: _render_api_map(root, evidence),
        LEDGER_REL: _render_ledger(root, evidence),
    }
    return {rel: text.encode("utf-8") for rel, text in docs.items()}


def write_documents(root, out_dir=None):
    root = Path(root)
    out_dir = Path(out_dir) if out_dir is not None else root / "docs" / "plans"
    docs = generate_documents(root)
    for rel, data in docs.items():
        path = out_dir / Path(rel).name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return docs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=str(DEFAULT_ROOT))
    ap.add_argument("--out-dir", default=None)
    args = ap.parse_args()
    write_documents(args.root, args.out_dir)
    print("render_evidence.py exit=0")


if __name__ == "__main__":
    main()
