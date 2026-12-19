# Plan r2 — U36: canonical JSON evidence and generated Markdown (R6 #7)

Supersedes `audit-0.10-karpal-verify-u36.md` for implementation. Base: `f7655d58881dccbb23a3dfe0c9fd48242eca3352`. Fresh worktree `/home/lucien/worktrees/Karpal/verify-u36-r2`, branch `verify-u36-r2`.

## Reason for redesign

The first U36 implementation did not converge: its checker attempted to reject arbitrary contradictory Markdown prose, producing repeated formatting/parser findings. U32–U35 are independently converged and merged; this is solely an evidence-representation failure. Do not resume or merge `verify-u36`.

**R2 rule: JSON is the only machine-checked authority. Markdown is generated output, never parsed as evidence.** CHANGELOG prose is human/reviewer-checked only. No arbitrary Markdown mutation or CommonMark parser arms race.

## Preserved binding oracles

1. Base `2453b82d0eac9125e8d84b4a8eeaed97ad152477`: `parse_smt_status("sat\nunsat")` → `Some(Unsat)` and `parse_smt_status("unsupported")` → `None`.
2. Final code HEAD `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2`: the same inputs → `Some(Sat)` and `Some(Unknown)`. Signature unchanged; behavior changed.
3. Historical U31 extraction remains **295 raw / 276 production / 19 fixture**, byte-identical retained JSON SHA `e2bcbc853b7f7627f98d62edc71574d8a53db4ed6fb9134a94833ab2cc474e02`. Correct only historical P245/P251 to behavior-only breaking and update its classification totals; preserve all occurrence rows and base/head.
4. U31 plan's owned-move E0509 occurs at final/current HEAD, not base; borrowed control runs with exactly three `x` lines.
5. Incremental `4312216c1cf855edad54e21ec7da8353e7b9418e..1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` extraction has **3 raw / 3 production / 0 fixture**, all additive U33 `json::JsonTranscriptPolicy` rows (type, `admission`, `error_marker`), retained byte-identical JSON SHA `e9f332a14e731bf0e3f2f0c9ae13a3f6b679607506c6868fdd4c7610770c1e38`.
6. Complete-declaration oracle compares **147 / 147** public function headers across the seven changed production files, zero changed, and detects a continuation-line-only mutation that the `pub`-line regex cannot see.
7. Alloc-only Clippy and the full final test matrix are green. No production source or test behavior changes.

## Canonical evidence model

Create `docs/plans/u36-mutations/evidence.json` as the single structured authority containing:

- schema version, incremental base/head and historical base/head;
- exact extraction counts, rows, retained paths and SHA-256 pins;
- declaration totals and continuation-mutation oracle reference;
- both exact parse-status input/output mappings and migration semantics;
- structured U32–U35 behavior/migration records;
- mutation source snapshot paths and per-unit totals: U32 **9**, U33 **11**, U34 **13**, U35 **30**, total **63 named kills / 0 compile failures / 0 survivors**;
- U35 exact required mappings and category totals **20 operation-only / 9 allocation / 1 output-oracle**, with per-case evidence distinguishing zero-allocation-failure cases;
- historical U19 **3 named / 5 individually filtered SIGABRT / 0 compile**, and the U31 oracle pin.

Retain portable source ledgers under `docs/plans/u36-mutations/source-results/{u32,u33,u34,u35}.json`, copied from the accepted orchestrator ledgers. Validate actual source verdicts, required mappings, controls, evidence and totals against `evidence.json`; do not merely compare against hardcoded Markdown strings.

## Generator and checker

Create:

- `docs/plans/u36-mutations/render_evidence.py` — reads `evidence.json` and deterministically generates `audit-0.10-karpal-verify-u36-api-map.md` and `audit-0.10-karpal-verify-u36-mutation-ledger.md`.
- `docs/plans/u36-mutations/check_u36_evidence.py` — validates canonical JSON schema/types/required values, actual source snapshots, retained extraction JSON, declaration/behavior evidence references and exact totals; regenerates both Markdown files into a temporary directory and requires byte-identical output.
- `docs/plans/u36-mutations/negative_probes.py` — mutates canonical JSON, source-result JSON and generator output mismatches. Wrong verdicts, categories, counts, mappings, missing snapshots, unexpected API rows and stale generated files must fail closed. It must not mutate or parse Markdown prose.

Keep/adapt the fresh-clone `extract_api.py`, `behavior_oracle.py` and `declaration_oracle.py`. Do not retain `check_u36_map.py` or any Markdown parser/checker from R1.

## Documentation edits

- `docs/plans/audit-0.10-karpal-verify-u23-map.md`: P245/P251 correction and classification totals only.
- `docs/plans/audit-0.10-karpal-verify-u31.md`: base/HEAD typo only.
- `CHANGELOG.md`: concise U32–U35 behavior/migration entries and explicit parse-status behavior mappings. This is reviewed prose, not machine-parsed authority.
- Generated U36 API map and mutation ledger, byte-produced from canonical JSON.

U34 wording is “no persistent cache; validation shared within each operation.”

## Acceptance and stop condition

Independent spec and quality reviews validate the canonical model, source evidence, generator byte stability and all oracles. Findings must identify a violation of this contract; requests to make arbitrary Markdown authoritative are out of scope. Do not add Markdown parsing back.

Fresh `target/gates/u36-r2-<attempt>` logs run the final integrated matrix, historical U31 checks, new extraction/behavior/declaration oracles, canonical checker and JSON/generator negative probes, plus alloc-only Clippy.

Implementer runs NO git commands in the governing worktree and leaves it dirty; isolated fresh-clone scripts may do git reads. Orchestrator owns independent reviews, integrated merge gates, commit/merge/push, R6 fix-round record and R7 contract/dispatch. If canonical JSON evidence itself cannot be validated without another parser loop, stop rather than adding a new prose checker.
