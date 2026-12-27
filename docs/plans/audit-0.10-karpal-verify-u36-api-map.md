# U36/U40 — final incremental API and behavior/evidence map

Schema `u36-evidence/2` extends the canonical U36 manifest with the accepted R7 U37–U39 mutation snapshots and the U40 incremental extraction; this generated document combines the historical U36 extraction with the U40 range since the U36 manifest head.

Incremental U36 range base `4312216c1cf855edad54e21ec7da8353e7b9418e` → head `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2`.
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

## U40 incremental extraction and declaration oracle

U40 incremental range base `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` → head `a64521baa96f1ab6cc89c1454ab5da2ae3c9548d` (since the U36 manifest head; contains U36 R2, U37, U38 and U39). Reproduce with `docs/plans/u36-mutations/extract_api.py --base 1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2 --head a64521baa96f1ab6cc89c1454ab5da2ae3c9548d --retained docs/plans/u36-mutations/api-records-u40.json`; retained records: `docs/plans/u36-mutations/api-records-u40.json` (SHA-256 `4c73f6bd2c1c3d4d3f24a24f681c7354778028e8cfc3cb5efe0d1671669e24be`).

- Raw `pub`-line diff: **79 = 78 additions + 1 removals**.
- Production-source-only scope (`karpal-verify/src`): **0 = 0 additions + 0 removals**.
- Test/fixture scope (`karpal-verify/tests`): **79**.
- Production classification: **addition 0**, **breaking 0**, **not-a-change 0**.
- Additive production API rows: **0**. U37 and U38 changed production behavior (`Sort::Named` SMT semantics in `smt.rs`; source-aware Lean diagnostic attribution in `runner.rs`/`report.rs`) without new public `pub` lines; U39 did not change production code outside `cfg(test)` gating.
- There are no production source rows to map for `incremental_u40`; all **79** extracted rows are fixture/test-scope public items listed below exactly as extracted.

### U40 exact extracted rows

| # | file | side | occ | line |
|---:|---|---|---:|---|
| 1 | `karpal-verify/tests/common/execution.rs` | `+` | 1 | `+pub const SMT_UNSAT: &str = "unsat\n";` |
| 2 | `karpal-verify/tests/common/execution.rs` | `+` | 2 | `+pub const SMT_SAT: &str = "sat\n";` |
| 3 | `karpal-verify/tests/common/execution.rs` | `+` | 3 | `+pub const KANI_SUCCESS: &str = "VERIFICATION:- SUCCESSFUL\n";` |
| 4 | `karpal-verify/tests/common/execution.rs` | `+` | 4 | `+pub const KANI_FAILED: &str = "VERIFICATION:- FAILED\n";` |
| 5 | `karpal-verify/tests/common/execution.rs` | `+` | 5 | `+pub const LEAN_CLEAN: &str = "";` |
| 6 | `karpal-verify/tests/common/execution.rs` | `+` | 6 | `+pub struct ExpectedExecution<'a> {` |
| 7 | `karpal-verify/tests/common/execution.rs` | `+` | 7 | `+    pub status: ExecutionStatus,` |
| 8 | `karpal-verify/tests/common/execution.rs` | `+` | 8 | `+    pub stdout: &'a str,` |
| 9 | `karpal-verify/tests/common/execution.rs` | `+` | 9 | `+    pub stderr: &'a str,` |
| 10 | `karpal-verify/tests/common/execution.rs` | `+` | 10 | `+    pub trusted: Option<bool>,` |
| 11 | `karpal-verify/tests/common/execution.rs` | `+` | 11 | `+    pub const fn exact(status: ExecutionStatus, stdout: &'a str) -> Self {` |
| 12 | `karpal-verify/tests/common/execution.rs` | `+` | 12 | `+    pub const fn trusted(self, trusted: bool) -> Self {` |
| 13 | `karpal-verify/tests/common/execution.rs` | `+` | 13 | `+pub struct LeanExpectation<'a> {` |
| 14 | `karpal-verify/tests/common/execution.rs` | `+` | 14 | `+    pub stdout: &'a str,` |
| 15 | `karpal-verify/tests/common/execution.rs` | `+` | 15 | `+    pub stderr: &'a str,` |
| 16 | `karpal-verify/tests/common/execution.rs` | `+` | 16 | `+    pub trusted: Option<bool>,` |
| 17 | `karpal-verify/tests/common/execution.rs` | `+` | 17 | `+    pub const fn new(stdout: &'a str, stderr: &'a str) -> Self {` |
| 18 | `karpal-verify/tests/common/execution.rs` | `+` | 18 | `+    pub const fn exact(stdout: &'a str) -> Self {` |
| 19 | `karpal-verify/tests/common/execution.rs` | `+` | 19 | `+    pub const fn clean() -> Self {` |
| 20 | `karpal-verify/tests/common/execution.rs` | `+` | 20 | `+    pub const fn trusted(self, trusted: bool) -> Self {` |
| 21 | `karpal-verify/tests/common/execution.rs` | `+` | 21 | `+pub struct ReportOracle<'a> {` |
| 22 | `karpal-verify/tests/common/execution.rs` | `+` | 22 | `+    pub smt: ExpectedExecution<'a>,` |
| 23 | `karpal-verify/tests/common/execution.rs` | `+` | 23 | `+    pub kani: ExpectedExecution<'a>,` |
| 24 | `karpal-verify/tests/common/execution.rs` | `+` | 24 | `+    pub lean: LeanExpectation<'a>,` |
| 25 | `karpal-verify/tests/common/execution.rs` | `+` | 25 | `+    pub require_smt_rows: bool,` |
| 26 | `karpal-verify/tests/common/execution.rs` | `+` | 26 | `+    pub require_kani_rows: bool,` |
| 27 | `karpal-verify/tests/common/execution.rs` | `+` | 27 | `+    pub require_lean_module: bool,` |
| 28 | `karpal-verify/tests/common/execution.rs` | `+` | 28 | `+    pub fn fixture_success() -> Self {` |
| 29 | `karpal-verify/tests/common/execution.rs` | `+` | 29 | `+    pub fn with_smt(mut self, smt: ExpectedExecution<'a>) -> Self {` |
| 30 | `karpal-verify/tests/common/execution.rs` | `+` | 30 | `+    pub fn with_kani(mut self, kani: ExpectedExecution<'a>) -> Self {` |
| 31 | `karpal-verify/tests/common/execution.rs` | `+` | 31 | `+    pub fn with_lean(mut self, lean: LeanExpectation<'a>) -> Self {` |
| 32 | `karpal-verify/tests/common/execution.rs` | `+` | 32 | `+    pub fn require_smt_rows(mut self, require: bool) -> Self {` |
| 33 | `karpal-verify/tests/common/execution.rs` | `+` | 33 | `+    pub fn require_kani_rows(mut self, require: bool) -> Self {` |
| 34 | `karpal-verify/tests/common/execution.rs` | `+` | 34 | `+    pub fn require_lean_module(mut self, require: bool) -> Self {` |
| 35 | `karpal-verify/tests/common/execution.rs` | `+` | 35 | `+    pub fn trusted(mut self, trusted: bool) -> Self {` |
| 36 | `karpal-verify/tests/common/execution.rs` | `+` | 36 | `+pub fn lean_expected_status(stdout: &str, stderr: &str) -> ExecutionStatus {` |
| 37 | `karpal-verify/tests/common/execution.rs` | `+` | 37 | `+pub fn assert_exact_stdout(result: &ExecutionResult, expected_stdout: &str, context: &str) {` |
| 38 | `karpal-verify/tests/common/execution.rs` | `+` | 38 | `+pub fn assert_exact_stderr(result: &ExecutionResult, expected_stderr: &str, context: &str) {` |
| 39 | `karpal-verify/tests/common/execution.rs` | `+` | 39 | `+pub fn assert_execution(` |
| 40 | `karpal-verify/tests/common/execution.rs` | `+` | 40 | `+pub fn assert_execution_with_stderr(` |
| 41 | `karpal-verify/tests/common/execution.rs` | `+` | 41 | `+pub fn assert_smt(` |
| 42 | `karpal-verify/tests/common/execution.rs` | `+` | 42 | `+pub fn assert_smt_with_stderr(` |
| 43 | `karpal-verify/tests/common/execution.rs` | `+` | 43 | `+pub fn assert_kani(` |
| 44 | `karpal-verify/tests/common/execution.rs` | `+` | 44 | `+pub fn assert_kani_with_stderr(` |
| 45 | `karpal-verify/tests/common/execution.rs` | `+` | 45 | `+pub fn assert_lean(` |
| 46 | `karpal-verify/tests/common/execution.rs` | `+` | 46 | `+pub fn assert_lean_stdout(result: &ExecutionResult, expected_stdout: &str, context: &str) {` |
| 47 | `karpal-verify/tests/common/execution.rs` | `+` | 47 | `+pub fn assert_trusted_success(result: &ExecutionResult, context: &str) {` |
| 48 | `karpal-verify/tests/common/execution.rs` | `+` | 48 | `+pub fn assert_untrusted_success(result: &ExecutionResult, context: &str) {` |
| 49 | `karpal-verify/tests/common/execution.rs` | `+` | 49 | `+pub fn assert_report_execution_with_rows<'a, S, K>(` |
| 50 | `karpal-verify/tests/common/execution.rs` | `+` | 50 | `+pub fn assert_report_execution(` |
| 51 | `karpal-verify/tests/common/execution.rs` | `+` | 51 | `+pub fn assert_present_report_execution(report: &VerificationReport, context: &str) {` |
| 52 | `karpal-verify/tests/common/execution.rs` | `+` | 52 | `+pub fn assert_process_failure(` |
| 53 | `karpal-verify/tests/common/execution.rs` | `+` | 53 | `+pub fn assert_process_failure_with_stderr(` |
| 54 | `karpal-verify/tests/common/execution.rs` | `+` | 54 | `+pub fn assert_external_provider_success(result: &ExecutionResult, context: &str) {` |
| 55 | `karpal-verify/tests/common/execution.rs` | `+` | 55 | `+pub fn assert_fixture_report_controls(` |
| 56 | `karpal-verify/tests/common/execution.rs` | `+` | 56 | `+pub fn test_support_plan(kind: CommandKind) -> InvocationPlan {` |
| 57 | `karpal-verify/tests/common/execution.rs` | `+` | 57 | `+pub fn test_support_smt_result(stdout: &str, status: ExecutionStatus) -> ExecutionResult {` |
| 58 | `karpal-verify/tests/common/execution.rs` | `+` | 58 | `+pub fn test_support_kani_result(stdout: &str, status: ExecutionStatus) -> ExecutionResult {` |
| 59 | `karpal-verify/tests/common/execution.rs` | `+` | 59 | `+pub fn test_support_lean_result(stdout: &str, status: ExecutionStatus) -> ExecutionResult {` |
| 60 | `karpal-verify/tests/common/execution.rs` | `+` | 60 | `+pub fn test_support_report_row(` |
| 61 | `karpal-verify/tests/common/execution.rs` | `+` | 61 | `+pub fn test_support_report(` |
| 62 | `karpal-verify/tests/common/execution.rs` | `+` | 62 | `+pub fn test_support_missing_lean_module() -> ModuleReport {` |
| 63 | `karpal-verify/tests/common/fixture.rs` | `+` | 1 | `+pub fn handle_identity_supported() -> bool {` |
| 64 | `karpal-verify/tests/common/fixture.rs` | `+` | 2 | `+pub fn cleanup_supported() -> bool {` |
| 65 | `karpal-verify/tests/common/fixture.rs` | `+` | 3 | `+pub struct CleanupHooks<'a> {` |
| 66 | `karpal-verify/tests/common/fixture.rs` | `+` | 4 | `+    pub after_clear: Option<&'a mut dyn FnMut(&Path)>,` |
| 67 | `karpal-verify/tests/common/fixture.rs` | `+` | 5 | `+    pub before_marker_removal: Option<&'a mut dyn FnMut(&Path)>,` |
| 68 | `karpal-verify/tests/common/fixture.rs` | `+` | 6 | `+pub struct OwnedFixtureDir {` |
| 69 | `karpal-verify/tests/common/fixture.rs` | `+` | 7 | `+    pub fn path(&self) -> &Path {` |
| 70 | `karpal-verify/tests/common/fixture.rs` | `+` | 8 | `+    pub fn marker_path(&self) -> &Path {` |
| 71 | `karpal-verify/tests/common/fixture.rs` | `+` | 9 | `+    pub fn token(&self) -> &str {` |
| 72 | `karpal-verify/tests/common/fixture.rs` | `+` | 10 | `+    pub fn cleanup_with(&self, hooks: CleanupHooks<'_>) -> bool {` |
| 73 | `karpal-verify/tests/common/fixture.rs` | `+` | 11 | `+pub fn candidate_name(base: &str, attempt: usize) -> String {` |
| 74 | `karpal-verify/tests/common/fixture.rs` | `+` | 12 | `+pub fn claim_unique(name: &str, candidate: impl FnMut(usize) -> PathBuf) -> OwnedFixtureDir {` |
| 75 | `karpal-verify/tests/common/fixture.rs` | `+` | 13 | `+pub fn claim_unique_without_handle_identity(` |
| 76 | `karpal-verify/tests/common/fixture.rs` | `+` | 14 | `+pub fn verify_preexisting_sentinel_survives(test_name: &str, label: &str, legacy_pattern: &str) {` |
| 77 | `karpal-verify/tests/common/mod.rs` | `+` | 1 | `+pub mod fixture;` |
| 78 | `karpal-verify/tests/common/mod.rs` | `+` | 2 | `+pub mod execution;` |
| 79 | `karpal-verify/tests/common/sh.rs` | `-` | 1 | `-pub fn data_file(content: &str) -> (PathBuf, String) {` |

U40 complete-declaration oracle: `docs/plans/u36-mutations/declaration_oracle.py` checked **124 headers** (22, 11, 0, 27, 28, 18, 3, 15) across the eight changed production files with **0 changed** (base 124 / head 124); continuation mutation control detected=True, regex matches=0, anchor `karpal-verify/src/smt.rs::export_bundle`. Retained result: `docs/plans/u36-mutations/source-results/declaration-u40.json` (SHA-256 `9eade182e68c1134f337387c0f507c36d323903fe751627547dd482db404c219`).

## U36 non-regex API inventory (multiline signatures, variants/payloads, trait impls, root exports)

Scope: retained U36 inventory for the incremental U36 range `4312216c1cf855edad54e21ec7da8353e7b9418e` → `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2`; these rows are U36 records, not U40 statements. The public re-export conclusion below is unchanged.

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
| B06 | U37 | SMT renders each `Sort::Named(name)` through an injective deterministic allocated identifier disjoint from built-in `Bool`, `Int` and `Real`, declares each distinct named sort exactly once before variable/function declarations in deterministic first-use order, and preserves byte-identical built-in-only scripts, metadata safety and existing public signatures. | SMT named-sort semantics (U37) |
| B07 | U38 | Lean diagnostic attribution validates source identity before physical-line fallback: direct paths whose module file identity matches the checked module and legitimate snapshot aliases whose filename encodes a matching digest prefix of at least eight hexadecimal characters of the source digest and matches the actual execution artifact or bound input digest attribute normally, while foreign files, unknown-file line-only fallback, digest-less snapshot prefixes and wrong-digest aliases are refused; raw module diagnostics and aggregate policy counts are preserved and certificate/receipt precedence is unchanged. Public signatures are unchanged, but the context-free legacy helpers `LeanOutput::theorem_diagnostics` and `LeanOutput::has_theorem_failure` changed behavior: they carry no module or digest identity, so physical-line-only attribution now fails closed; for an in-span diagnostic at `KarpalVerify.lean:10:2`, `theorem_diagnostics` goes from one result to none and `has_theorem_failure` from true to false. Callers needing module-aware attribution should use `LeanOutput::theorem_diagnostics_in_module` and `LeanOutput::has_theorem_failure_in_module`. | source-aware Lean diagnostic attribution (U38) |
| B08 | U39 | Test-harness fixture safety and integrity: predictable fixture roots are claimed with ownership markers and sentinel survival, a shared execution oracle covers read/assertion outcomes, the certificate test uses the writer-issued genuine 377-byte associativity script, and non-Unix/non-Linux Unix cfg projections compile and run; the failed-read class carries recorded residuals and U39 closed at achieved scope without meeting its zero-P1/P2 gate. | fixture safety and integrity at achieved scope (U39), residuals R1-R7 in audit-0.10-karpal-verify-u39.md |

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
