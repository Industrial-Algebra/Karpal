# U36 — final incremental API and behavior/evidence map

Incremental range base `4312216c1cf855edad54e21ec7da8353e7b9418e` → final head `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2`.
Historical cumulative map: `docs/plans/audit-0.10-karpal-verify-u23-map.md` (base `2453b82d0eac9125e8d84b4a8eeaed97ad152477` → head `4312216c1cf855edad54e21ec7da8353e7b9418e`). Its retained extraction byte oracle `docs/plans/u31-mutations/api-records.json` (SHA-256 `e2bcbc853b7f7627f98d62edc71574d8a53db4ed6fb9134a94833ab2cc474e02`) and all 295/276/19 occurrence-keyed rows are preserved. R6 #7 corrects only P245/P251 in that historical map: `parse_smt_status` is a behavior-only breaking change, not `not-a-change`; production classification totals become addition 138, breaking 128, not-a-change 10.

## Extraction (fresh clone)

Command/scope: `git diff --unified=0 4312216c1cf855edad54e21ec7da8353e7b9418e 1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2 -- karpal-verify/src karpal-verify/tests`, selecting changed lines matching exactly `^[+-]\s*pub `, occurrence counted per `(file, side)`. Reproduce with `docs/plans/u36-mutations/extract_api.py` (fresh disposable clone under `target/u36-mutations`); retained records: `docs/plans/u36-mutations/api-records.json` (SHA-256 `e9f332a14e731bf0e3f2f0c9ae13a3f6b679607506c6868fdd4c7610770c1e38`).

Separate complete-declaration oracle: `docs/plans/u36-mutations/declaration_oracle.py` extracts every complete public function declaration header (`pub fn`, including `const`/`unsafe`/`async`/`extern` qualifiers, generics, parameters, return type and `where` clauses across continuation lines) from both revisions in a fresh clone for the seven changed production files and compares them exactly. It checked 147 headers (9, 2, 63, 27, 28, 3, 15) with 0 changed. This is a separate oracle, not the `^[+-]\s*pub ` regex line extraction; a continuation-line header edit is invisible to the regex but is caught by the complete-declaration comparison (control detected=True, regex matches=0, anchor `karpal-verify/src/json.rs::decode_top_level_string_field_with_work`).

### Counts

- Raw `pub`-line diff: **3 = 3 additions + 0 removals** (1 file).
- Production-source-only scope (`karpal-verify/src`): **3 = 3 additions + 0 removals**.
- Test/fixture scope (`karpal-verify/tests`): **0**.
- Production classification: **addition 3**, **breaking 0**, **not-a-change 0**.
- Production rows were extracted, not assumed zero: all **3** production rows are new public items in `json.rs` and are mapped below. There are **0** fixture rows and **0** unexpected production API rows.

## Production source rows (3)

| key | file | side | occ | line | kind | destination |
|---|---|---|---:|---|---|---|
| A01 | `karpal-verify/src/json.rs` | `+` | 1 | `+pub struct JsonTranscriptPolicy {` | addition | `json::JsonTranscriptPolicy` added (U33) |
| A02 | `karpal-verify/src/json.rs` | `+` | 2 | `+    pub admission: bool,` | addition | `json::JsonTranscriptPolicy` added (U33) |
| A03 | `karpal-verify/src/json.rs` | `+` | 3 | `+    pub error_marker: bool,` | addition | `json::JsonTranscriptPolicy` added (U33) |

`karpal_verify::json::JsonTranscriptPolicy` is a new public module-level type with public fields `admission` and `error_marker` and derives `Debug, Clone, Copy, PartialEq, Eq, Default`; it is additive and is not re-exported at the crate root. All 3 rows resolve to the single current `[Unreleased]` bullet **`json::JsonTranscriptPolicy` added (U33)**.

## Non-regex API inventory (multiline signatures, variants/payloads, trait impls, root exports)

| id | group | location / evidence | classification | destination / reason |
|---|---|---|---|---|
| I01 | Multiline public signatures | `karpal-verify/src/{json,kani,obligation,report,runner,smt,trust}.rs`; complete-declaration oracle `u36-mutations/declaration_oracle.py` | no-change | Complete-declaration comparison of all 147 public function headers (9/2/63/27/28/3/15) found 0 changed; separate from regex extraction of changed `pub` lines. |
| I02 | Public enum variants/payloads | `karpal-verify/src/report.rs`, `json.rs`, `runner.rs` | no-change | No public enum variant/payload edited; `MappingValidation` is a private report helper and `Frame::Object` is a private JSON parser field. |
| I03 | Public trait impls / derives | `json.rs::JsonTranscriptPolicy` (`Debug, Clone, Copy, PartialEq, Eq, Default`) | addition | `json::JsonTranscriptPolicy` added (U33) |
| I04 | Private trait impls / visibility | private `obligation.rs` modules (`work_counters`, `candidate_state`, `ready_frontier`, `adjacency`), private report/json helpers | no-change | Types/helpers are private or `pub(super)`/`pub(crate)` (`decode_top_level_string_fields_with_policy`, `validate_direct_identity`, `validate_module_path_and_operand`, `is_prohibited_text_control`, `obligation_digest`); not exported API and no migration needed. |
| I05 | Root re-exports | `karpal-verify/src/lib.rs` unchanged between base and head | no-change | No root re-export or member list changed; `JsonTranscriptPolicy` remains module-only at `karpal_verify::json`; no unexpected production API row. |

## Behavior-only changes (no new `pub` line except A01–A03)

| id | unit | behavior statement | destination |
|---|---|---|---|
| B01 | U32 | Inert SMT metadata: `obligation.name`, `property` and `summary()` render as exactly one sanitized physical comment line each (prohibited controls replaced by `?`), so metadata cannot inject directives or promote false; ordinary SMT bytes and Lean's CR/LF refusal remain. Kani Rust strings and `// property:` comments are direction-safe/control-sanitized, preserving ordinary escaping and original assertion-message bytes. | backend literal and comment safety (U32) |
| B02 | U33 | Streaming JSON transcript policy evaluates decoded string values (keys excluded) with ASCII-case-insensitive `sorry` admission and error markers, aggregates once per original physical record, commits no partial effects on malformed records, avoids duplicate error diagnostics when severity is `error`, and preserves strict top-level selection. Direct certificate issuance checks SMT/Kani position (`binding.position() == plan.obligation_id == Some(position)`) and Lean positions plus module path/operand identity after private rejection → unobserved → execution changed → unbound → not checking precedence. | streaming JSON transcript policy and direct-certificate identity (U33) |
| B03 | U34 | Canonical attribution validates the complete ordered theorem map (all derived fields and both span endpoints), row identities/witnesses, per operation with no persistent cache; validation shared within each operation; refuses inconsistent maps as typed `theorem mapping` without reattribution, anchors transcript attribution to original evidence (observed receipt or non-dry matching artifact digest; dry runs do not drive row/module theorem failures), separates dry/transcript paths, and preserves receipt/statement/valid-prefix precedence. | report attribution integrity (U34) |
| B04 | U35 | Borrowed deterministic validation uses borrowed adjacency and a deterministic ready frontier; Kani builds the reserved-name set once and passes it by reference; exact topological order, cycle/undeclared error behavior, Kani output bytes and error text are preserved; operation and allocation counters are isolated for counted-work bounds. | deterministic validation and Kani allocation work bounds (U35) |
| B05 | U36 | Historical P245/P251 correction and explicit behavior-only migration: at base `2453b82d0eac9125e8d84b4a8eeaed97ad152477`, `parse_smt_status("sat\nunsat")` is `Some(Unsat)` and `parse_smt_status("unsupported")` is `None`; at final head `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` (and historical map head `4312216c`), `parse_smt_status("sat\nunsat")` is `Some(Sat)` and `parse_smt_status("unsupported")` is `Some(Unknown)`. | `parse_smt_status` behavior-only migration (U36): `parse_smt_status("sat\nunsat")` base `Some(Unsat)` -> final HEAD `Some(Sat)`; `parse_smt_status("unsupported")` base `None` -> final HEAD `Some(Unknown)` |

## Parse-status behavior oracle and migration

Oracle script: `docs/plans/u36-mutations/behavior_oracle.py`; function `parse_smt_status(stdout: &str) -> Option<ExecutionStatus>`; signature unchanged `true`. Migration record identifier: **B05**.

| label | input | base `2453b82d0eac9125e8d84b4a8eeaed97ad152477` | final `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` |
|---|---|---|---|
| multi | `"sat\nunsat"` | `Some(Unsat)` | `Some(Sat)` |
| unsupported | `"unsupported"` | `None` | `Some(Unknown)` |

Historical map head `4312216c1cf855edad54e21ec7da8353e7b9418e` has outputs `multi=Some(Sat)`, `unsupported=Some(Unknown)`; base and final output mappings above are exact.

## Migrations

- **No migration for internal/private helpers:** U32/U34/U35 helpers and the U33 decoder/identity helpers are internal (`pub(crate)`, `pub(super)` or private); existing public signatures remain unchanged, proved by the complete-declaration oracle's 147 unchanged public function headers (0 changed) across the seven changed production files; separate from the extractor's three additive `JsonTranscriptPolicy` rows.
- **`parse_smt_status` is the explicit behavior-only migration:** the signature `parse_smt_status(stdout: &str) -> Option<ExecutionStatus>` is unchanged, but callers requiring base's last-status-wins behavior or rejection of `unsupported` must adjust to current `parse_smt_output` semantics. Exact input/output mapping: `parse_smt_status("sat\nunsat")`: base `Some(Unsat)` → final HEAD `Some(Sat)`; `parse_smt_status("unsupported")`: base `None` → final HEAD `Some(Unknown)`. No new public parser signature is introduced.
- **Additive U33 type:** `json::JsonTranscriptPolicy` is new and module-level; existing public callers need no struct/enum migration, and no root re-export is added.
- **No production source or test behavior changes:** U36 is documentation/evidence only; U32–U35 behavior is already fixed and no external prover is run by U36.

## Historical boundary records

- **Historical U31 extraction:** `docs/plans/u31-mutations/api-records.json` SHA-256 `e2bcbc853b7f7627f98d62edc71574d8a53db4ed6fb9134a94833ab2cc474e02`, base `2453b82d0eac9125e8d84b4a8eeaed97ad152477` → head `4312216c1cf855edad54e21ec7da8353e7b9418e`, counts raw 295 / production 276 / fixture 19; preserved byte-identically. Corrected rows: P245 (`karpal-verify/src/runner.rs` `-` occ 4, `-pub fn parse_smt_status(stdout: &str) -> Option<ExecutionStatus> {`) not-a-change → breaking via B05, P251 (`karpal-verify/src/runner.rs` `+` occ 41, `+pub fn parse_smt_status(stdout: &str) -> Option<ExecutionStatus> {`) not-a-change → breaking via B05.
- **Historical U19 record:** corrected 3 named + 5 aborts + 0 compile + 0 survivors of 8, abort signal `SIGABRT (signal 6)`. Owned-move oracle: base `2453b82d0eac9125e8d84b4a8eeaed97ad152477` rc 0; final code HEAD `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` rc 101 `E0509`; borrowed-field control at `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` rc 0 stdout exactly `['x', 'x', 'x']`.
