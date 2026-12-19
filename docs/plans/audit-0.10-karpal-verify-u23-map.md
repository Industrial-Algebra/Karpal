# U23/U31 — final cumulative `pub`-line API map

Base `2453b82d0eac9125e8d84b4a8eeaed97ad152477` → head `4312216c1cf855edad54e21ec7da8353e7b9418e`.
Machine extraction oracle: `docs/plans/u31-mutations/api-records.json` (SHA-256 `e2bcbc853b7f7627f98d62edc71574d8a53db4ed6fb9134a94833ab2cc474e02`).
Extraction command/scope: `git diff --unified=0 2453b82d0eac9125e8d84b4a8eeaed97ad152477 4312216c1cf855edad54e21ec7da8353e7b9418e -- karpal-verify/src karpal-verify/tests` then select changed lines matching exactly `^[+-]\s*pub `; occurrence is counted per `(file, side)`. `source` is paths under `karpal-verify/src` (276 lines, 17 files); `fixture` is paths under `karpal-verify/tests` (19 lines, 3 files). Reproduce with `docs/plans/u31-mutations/extract_api.py` and check with `docs/plans/u31-mutations/check_u23_map.py`.

## Counts

- Raw `pub`-line diff: **295 = 238 additions + 57 removals** (20 files).
- Production-source-only scope: **276 = 219 additions + 57 removals** (17 files).
- Test/fixture scope classified separately (not public API): **19 = 19 additions + 0 removals** (3 files under `karpal-verify/tests`).
- Production classification: **addition 138**, **breaking 128**, **not-a-change 10** (R6 #7 reclassifies P245/P251 from not-a-change to breaking; extraction counts remain raw 295 / production 276 / fixture 19).
- Test/fixture classification: **test-fixture-non-api 19**.

Rows are keyed by **file / side / occurrence** (occurrence is counted per file and per side), not by text, because identical field lines repeat. Every row maps exactly once to a current `[Unreleased]` CHANGELOG bullet key or an explicit `not-a-change` reason; `check_u23_map.py` resolves each destination in `CHANGELOG.md`.

## Production source rows (276)

| key | file | side | occ | line | kind | destination |
|---|---|---|---:|---|---|---|
| P001 | `karpal-verify/src/artifact.rs` | `+` | 1 | `+pub enum ArtifactError {` | breaking | artifact writers return `Result<ArtifactBatch, ArtifactError>` |
| P002 | `karpal-verify/src/artifact.rs` | `+` | 2 | `+pub enum ArtifactKind {` | addition | `ArtifactKind` (`Smt`, `Lean`, `Kani`) and `ArtifactBatch::{record, plan}` added |
| P003 | `karpal-verify/src/artifact.rs` | `+` | 3 | `+    pub id: Option<usize>,` | breaking | `ArtifactRecord` gains `id: Option<usize>` |
| P004 | `karpal-verify/src/artifact.rs` | `+` | 4 | `+    pub kind: ArtifactKind,` | breaking | `ArtifactRecord` gains `id: Option<usize>` |
| P005 | `karpal-verify/src/artifact.rs` | `+` | 5 | `+    pub fn record(&self, kind: ArtifactKind, id: usize) -> Option<&ArtifactRecord> {` | addition | `ArtifactKind` (`Smt`, `Lean`, `Kani`) and `ArtifactBatch::{record, plan}` added |
| P006 | `karpal-verify/src/artifact.rs` | `+` | 6 | `+    pub fn plan(&self, kind: crate::CommandKind, id: usize) -> Option<&InvocationPlan> {` | addition | `ArtifactKind` (`Smt`, `Lean`, `Kani`) and `ArtifactBatch::{record, plan}` added |
| P007 | `karpal-verify/src/artifact.rs` | `+` | 7 | `+    pub fn validate(&self) -> Result<(), ArtifactError> {` | addition | `ArtifactLayout::validate` and `ArtifactError::{NonUtf8Dir, Invocation}` are new (U14) |
| P008 | `karpal-verify/src/bundle.rs` | `+` | 1 | `+    pub fn validate(&self) -> Result<(), ObligationError> {` | addition | `ObligationBundle::validate` added |
| P009 | `karpal-verify/src/bundle.rs` | `-` | 1 | `-    pub fn monoid(name: impl Into<String>, origin: Origin, signature: &AlgebraicSignature) -> Self {` | breaking | six bundle constructors take explicit carrier |
| P010 | `karpal-verify/src/bundle.rs` | `+` | 2 | `+    pub fn semigroup_in(` | addition | six bundle constructors take explicit carrier |
| P011 | `karpal-verify/src/bundle.rs` | `+` | 3 | `+    pub fn monoid(` | breaking | six bundle constructors take explicit carrier |
| P012 | `karpal-verify/src/bundle.rs` | `+` | 4 | `+    pub fn monoid_in(` | addition | six bundle constructors take explicit carrier |
| P013 | `karpal-verify/src/bundle.rs` | `-` | 2 | `-    pub fn group(name: impl Into<String>, origin: Origin, signature: &AlgebraicSignature) -> Self {` | breaking | six bundle constructors take explicit carrier |
| P014 | `karpal-verify/src/bundle.rs` | `+` | 5 | `+    pub fn group(` | breaking | six bundle constructors take explicit carrier |
| P015 | `karpal-verify/src/bundle.rs` | `-` | 3 | `-    pub fn semiring(` | breaking | six bundle constructors take explicit carrier |
| P016 | `karpal-verify/src/bundle.rs` | `+` | 6 | `+    pub fn group_in(` | addition | six bundle constructors take explicit carrier |
| P017 | `karpal-verify/src/bundle.rs` | `+` | 7 | `+    pub fn semiring(` | breaking | six bundle constructors take explicit carrier |
| P018 | `karpal-verify/src/bundle.rs` | `+` | 8 | `+    pub fn semiring_in(` | addition | six bundle constructors take explicit carrier |
| P019 | `karpal-verify/src/bundle.rs` | `-` | 4 | `-    pub fn ring(name: impl Into<String>, origin: Origin, signature: &AlgebraicSignature) -> Self {` | breaking | six bundle constructors take explicit carrier |
| P020 | `karpal-verify/src/bundle.rs` | `+` | 9 | `+    pub fn ring(` | breaking | six bundle constructors take explicit carrier |
| P021 | `karpal-verify/src/bundle.rs` | `+` | 10 | `+    pub fn ring_in(` | addition | six bundle constructors take explicit carrier |
| P022 | `karpal-verify/src/bundle.rs` | `+` | 11 | `+    pub fn lattice(` | breaking | six bundle constructors take explicit carrier |
| P023 | `karpal-verify/src/bundle.rs` | `-` | 5 | `-    pub fn lattice(` | breaking | six bundle constructors take explicit carrier |
| P024 | `karpal-verify/src/bundle.rs` | `+` | 12 | `+    pub fn lattice_in(` | addition | six bundle constructors take explicit carrier |
| P025 | `karpal-verify/src/command.rs` | `+` | 1 | `+pub enum InvocationError {` | breaking | `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14) |
| P026 | `karpal-verify/src/command.rs` | `+` | 2 | `+pub struct PlanBinding {` | addition | export-derived `PlanBinding` replaces caller-settable plan digests |
| P027 | `karpal-verify/src/command.rs` | `+` | 3 | `+    pub fn backend(&self) -> CommandKind {` | addition | export-derived `PlanBinding` replaces caller-settable plan digests |
| P028 | `karpal-verify/src/command.rs` | `+` | 4 | `+    pub fn position(&self) -> Option<usize> {` | addition | export-derived `PlanBinding` replaces caller-settable plan digests |
| P029 | `karpal-verify/src/command.rs` | `+` | 5 | `+    pub fn statement_digests(&self) -> &[String] {` | addition | export-derived `PlanBinding` replaces caller-settable plan digests |
| P030 | `karpal-verify/src/command.rs` | `+` | 6 | `+    pub fn input_digests(&self) -> &[String] {` | addition | export-derived `PlanBinding` replaces caller-settable plan digests |
| P031 | `karpal-verify/src/command.rs` | `+` | 7 | `+    pub fn driver(&self) -> Option<LeanDriver> {` | addition | checking-invocation grammar, owned project staging and layout containment |
| P032 | `karpal-verify/src/command.rs` | `+` | 8 | `+    pub fn selector(&self) -> Option<&str> {` | addition | checking-invocation grammar, owned project staging and layout containment |
| P033 | `karpal-verify/src/command.rs` | `+` | 9 | `+    pub fn module(&self) -> Option<&str> {` | addition | export-derived `PlanBinding` replaces caller-settable plan digests |
| P034 | `karpal-verify/src/command.rs` | `+` | 10 | `+    pub obligation_id: Option<usize>,` | breaking | `InvocationPlan` gains `obligation_id |
| P035 | `karpal-verify/src/command.rs` | `+` | 11 | `+    pub binding: Option<PlanBinding>,` | breaking | export-derived `PlanBinding` replaces caller-settable plan digests |
| P036 | `karpal-verify/src/command.rs` | `+` | 12 | `+    pub fn with_obligation_id(mut self, obligation_id: usize) -> Self {` | addition | `InvocationPlan::with_obligation_id` added |
| P037 | `karpal-verify/src/command.rs` | `-` | 1 | `-    pub fn smt(config: &SmtConfig, script: impl AsRef<Path>) -> Self {` | breaking | `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14) |
| P038 | `karpal-verify/src/command.rs` | `+` | 13 | `+    pub fn smt(config: &SmtConfig, script: impl AsRef<Path>) -> Result<Self, InvocationError> {` | breaking | `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14) |
| P039 | `karpal-verify/src/command.rs` | `-` | 2 | `-    pub fn lean(config: &LeanConfig, module: impl AsRef<Path>) -> Self {` | breaking | `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14) |
| P040 | `karpal-verify/src/command.rs` | `+` | 14 | `+    pub fn lean(config: &LeanConfig, module: impl AsRef<Path>) -> Result<Self, InvocationError> {` | breaking | `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14) |
| P041 | `karpal-verify/src/command.rs` | `-` | 3 | `-    pub fn kani(config: &KaniConfig, harness: impl AsRef<Path>, harness_name: &str) -> Self {` | breaking | `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14) |
| P042 | `karpal-verify/src/command.rs` | `+` | 15 | `+    pub fn lean_in_project(` | addition | checking-invocation grammar, owned project staging and layout containment |
| P043 | `karpal-verify/src/command.rs` | `+` | 16 | `+    pub fn kani(` | breaking | `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14) |
| P044 | `karpal-verify/src/export.rs` | `-` | 1 | `-pub fn export_smt_bundle(bundle: &ObligationBundle) -> Vec<(String, String)> {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P045 | `karpal-verify/src/export.rs` | `+` | 1 | `+pub fn export_smt_bundle(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P046 | `karpal-verify/src/export.rs` | `-` | 2 | `-pub fn export_lean_bundle(module_name: &str, bundle: &ObligationBundle) -> String {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P047 | `karpal-verify/src/export.rs` | `+` | 2 | `+pub fn export_lean_bundle(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P048 | `karpal-verify/src/export.rs` | `-` | 3 | `-pub fn export_lean_bundle_structured(module_name: &str, bundle: &ObligationBundle) -> LeanExport {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P049 | `karpal-verify/src/export.rs` | `+` | 3 | `+pub fn export_lean_bundle_structured(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P050 | `karpal-verify/src/export.rs` | `-` | 4 | `-pub fn export_smt_batch(obligations: &[Obligation]) -> Vec<(String, String)> {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P051 | `karpal-verify/src/export.rs` | `+` | 4 | `+pub fn export_smt_batch(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P052 | `karpal-verify/src/hash.rs` | `+` | 1 | `+pub fn sha256_hex(bytes: &[u8]) -> String {` | addition | `hash` module and `hash::sha256_hex` added |
| P053 | `karpal-verify/src/json.rs` | `+` | 1 | `+pub fn escape_string(s: &str) -> String {` | addition | `json` module (`escape_string`, `string`) |
| P054 | `karpal-verify/src/json.rs` | `+` | 2 | `+pub fn string(s: &str) -> String {` | addition | `json` module (`escape_string`, `string`) |
| P055 | `karpal-verify/src/json.rs` | `+` | 3 | `+pub const JSON_MAX_DEPTH: usize = 64;` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P056 | `karpal-verify/src/json.rs` | `+` | 4 | `+pub enum JsonRecordError {` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P057 | `karpal-verify/src/json.rs` | `+` | 5 | `+pub struct JsonObjectWork {` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P058 | `karpal-verify/src/json.rs` | `+` | 6 | `+    pub depth: usize,` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P059 | `karpal-verify/src/json.rs` | `+` | 7 | `+    pub key_count: usize,` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P060 | `karpal-verify/src/json.rs` | `+` | 8 | `+    pub key_comparisons: usize,` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P061 | `karpal-verify/src/json.rs` | `+` | 9 | `+    pub fn key_comparison_bound(&self) -> usize {` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P062 | `karpal-verify/src/json.rs` | `+` | 10 | `+    pub fn within_bound(&self) -> bool {` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P063 | `karpal-verify/src/json.rs` | `+` | 11 | `+pub fn key_comparison_bound(key_count: usize) -> usize {` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P064 | `karpal-verify/src/json.rs` | `+` | 12 | `+pub struct JsonWorkReport {` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P065 | `karpal-verify/src/json.rs` | `+` | 13 | `+    pub objects: Vec<JsonObjectWork>,` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P066 | `karpal-verify/src/json.rs` | `+` | 14 | `+pub fn decode_quoted_string(literal: &str) -> Option<String> {` | addition | Lean JSON diagnostic lines must be complete top-level records (U17) |
| P067 | `karpal-verify/src/json.rs` | `+` | 15 | `+pub fn decode_json_string_value(line: &str, key: &str) -> Option<String> {` | addition | `json::decode_json_string_value` added (U11) |
| P068 | `karpal-verify/src/json.rs` | `+` | 16 | `+pub fn decode_top_level_string_field(` | addition | Lean JSON diagnostic lines must be complete top-level records (U17) |
| P069 | `karpal-verify/src/json.rs` | `+` | 17 | `+pub fn decode_top_level_string_field_with_work(` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P070 | `karpal-verify/src/kani.rs` | `-` | 1 | `-pub fn export_kani_harness(obligation: &Obligation) -> KaniHarness {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P071 | `karpal-verify/src/kani.rs` | `+` | 1 | `+pub fn export_kani_harness(obligation: &Obligation) -> Result<KaniHarness, ObligationError> {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P072 | `karpal-verify/src/kani.rs` | `-` | 2 | `-pub fn export_kani_bundle(bundle: &ObligationBundle) -> Vec<KaniHarness> {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P073 | `karpal-verify/src/kani.rs` | `+` | 2 | `+pub fn export_kani_bundle(bundle: &ObligationBundle) -> Result<Vec<KaniHarness>, ObligationError> {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P074 | `karpal-verify/src/lean.rs` | `-` | 1 | `-    pub fn for_obligations(obligations: &[Obligation]) -> Self {` | breaking | Lean identifiers are quoted, non-lossy and strictly validated |
| P075 | `karpal-verify/src/lean.rs` | `+` | 1 | `+    pub fn for_obligations(_obligations: &[Obligation]) -> Self {` | breaking | Lean identifiers are quoted, non-lossy and strictly validated |
| P076 | `karpal-verify/src/lean.rs` | `-` | 2 | `-    pub fn export_module(module_name: &str, obligations: &[Obligation]) -> String {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P077 | `karpal-verify/src/lean.rs` | `+` | 2 | `+    pub fn export_module(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P078 | `karpal-verify/src/lean.rs` | `-` | 3 | `-    pub fn export(module_name: &str, obligations: &[Obligation]) -> LeanExport {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P079 | `karpal-verify/src/lean.rs` | `+` | 3 | `+    pub fn export(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P080 | `karpal-verify/src/lean.rs` | `-` | 4 | `-    pub fn export_bundle(module_name: &str, bundle: &ObligationBundle) -> String {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P081 | `karpal-verify/src/lean.rs` | `+` | 4 | `+    pub fn export_bundle(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P082 | `karpal-verify/src/lean.rs` | `-` | 5 | `-    pub fn export_bundle_structured(module_name: &str, bundle: &ObligationBundle) -> LeanExport {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P083 | `karpal-verify/src/lean.rs` | `+` | 5 | `+    pub fn export_bundle_structured(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P084 | `karpal-verify/src/lean.rs` | `-` | 6 | `-pub fn export(module_name: &str, obligations: &[Obligation]) -> LeanExport {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P085 | `karpal-verify/src/lean.rs` | `+` | 6 | `+pub fn export(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P086 | `karpal-verify/src/lean.rs` | `-` | 7 | `-pub fn export_module(module_name: &str, obligations: &[Obligation]) -> String {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P087 | `karpal-verify/src/lean.rs` | `+` | 7 | `+pub fn export_module(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P088 | `karpal-verify/src/lib.rs` | `+` | 1 | `+pub mod hash;` | addition | `hash` module and `hash::sha256_hex` added |
| P089 | `karpal-verify/src/lib.rs` | `+` | 2 | `+pub mod json;` | addition | `json` module (`escape_string`, `string`) |
| P090 | `karpal-verify/src/lib.rs` | `-` | 1 | `-pub use command::{CommandKind, InvocationPlan, KaniConfig, LeanConfig, LeanDriver, SmtConfig};` | not-a-change | not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table |
| P091 | `karpal-verify/src/lib.rs` | `+` | 3 | `+pub use command::{` | not-a-change | not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table |
| P092 | `karpal-verify/src/lib.rs` | `+` | 4 | `+pub use json::escape_string as escape_json_string;` | addition | `json` module (`escape_string`, `string`) |
| P093 | `karpal-verify/src/lib.rs` | `-` | 2 | `-pub use obligation::{Declaration, Obligation, Origin, ProofDialect, Sort, Term, VerificationTier};` | not-a-change | not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table |
| P094 | `karpal-verify/src/lib.rs` | `+` | 5 | `+pub use obligation::{` | not-a-change | not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table |
| P095 | `karpal-verify/src/lib.rs` | `-` | 3 | `-pub use signature::{AlgebraicSignature, BinarySymbol, ConstantSymbol, UnarySymbol};` | not-a-change | not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table |
| P096 | `karpal-verify/src/lib.rs` | `+` | 6 | `+pub use signature::{` | not-a-change | not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table |
| P097 | `karpal-verify/src/obligation.rs` | `+` | 1 | `+pub struct HasLeftIdentity;` | addition | law marker structs |
| P098 | `karpal-verify/src/obligation.rs` | `+` | 2 | `+pub struct HasRightIdentity;` | addition | law marker structs |
| P099 | `karpal-verify/src/obligation.rs` | `+` | 3 | `+pub struct HasIdentity;` | addition | law marker structs |
| P100 | `karpal-verify/src/obligation.rs` | `+` | 4 | `+pub struct LeftDistributes;` | addition | law marker structs |
| P101 | `karpal-verify/src/obligation.rs` | `+` | 5 | `+pub struct RightDistributes;` | addition | law marker structs |
| P102 | `karpal-verify/src/obligation.rs` | `+` | 6 | `+pub struct LeftAnnihilates;` | addition | law marker structs |
| P103 | `karpal-verify/src/obligation.rs` | `+` | 7 | `+pub struct RightAnnihilates;` | addition | law marker structs |
| P104 | `karpal-verify/src/obligation.rs` | `-` | 1 | `-pub struct Declaration {` | breaking | `Declaration` is now an enum |
| P105 | `karpal-verify/src/obligation.rs` | `-` | 2 | `-    pub name: String,` | breaking | `Declaration` is now an enum |
| P106 | `karpal-verify/src/obligation.rs` | `-` | 3 | `-    pub sort: Sort,` | breaking | `Declaration` is now an enum |
| P107 | `karpal-verify/src/obligation.rs` | `-` | 4 | `-    pub fn new(name: impl Into<String>, sort: Sort) -> Self {` | breaking | `Declaration` is now an enum |
| P108 | `karpal-verify/src/obligation.rs` | `+` | 8 | `+pub enum ArithOp {` | addition | `ArithOp` (`Add`, `Sub`, `Mul`, `Neg`) |
| P109 | `karpal-verify/src/obligation.rs` | `+` | 9 | `+    pub fn arith(op: ArithOp, args: impl IntoIterator<Item = Term>) -> Self {` | addition | `ArithOp` (`Add`, `Sub`, `Mul`, `Neg`) |
| P110 | `karpal-verify/src/obligation.rs` | `+` | 10 | `+    pub fn add(l: Term, r: Term) -> Self {` | addition | `ArithOp` (`Add`, `Sub`, `Mul`, `Neg`) |
| P111 | `karpal-verify/src/obligation.rs` | `+` | 11 | `+    pub fn sub(l: Term, r: Term) -> Self {` | addition | `ArithOp` (`Add`, `Sub`, `Mul`, `Neg`) |
| P112 | `karpal-verify/src/obligation.rs` | `+` | 12 | `+    pub fn mul(l: Term, r: Term) -> Self {` | addition | `ArithOp` (`Add`, `Sub`, `Mul`, `Neg`) |
| P113 | `karpal-verify/src/obligation.rs` | `+` | 13 | `+    pub fn neg(t: Term) -> Self {` | addition | `ArithOp` (`Add`, `Sub`, `Mul`, `Neg`) |
| P114 | `karpal-verify/src/obligation.rs` | `+` | 14 | `+pub struct Parameter {` | addition | declaration/symbol API added |
| P115 | `karpal-verify/src/obligation.rs` | `+` | 15 | `+    pub name: String,` | addition | declaration/symbol API added |
| P116 | `karpal-verify/src/obligation.rs` | `+` | 16 | `+    pub sort: Sort,` | addition | declaration/symbol API added |
| P117 | `karpal-verify/src/obligation.rs` | `+` | 17 | `+pub struct SymbolDeclaration {` | addition | declaration/symbol API added |
| P118 | `karpal-verify/src/obligation.rs` | `+` | 18 | `+    pub name: String,` | addition | declaration/symbol API added |
| P119 | `karpal-verify/src/obligation.rs` | `+` | 19 | `+    pub parameters: Vec<Parameter>,` | addition | declaration/symbol API added |
| P120 | `karpal-verify/src/obligation.rs` | `+` | 20 | `+    pub result: Sort,` | addition | declaration/symbol API added |
| P121 | `karpal-verify/src/obligation.rs` | `+` | 21 | `+    pub body: Option<Term>,` | addition | declaration/symbol API added |
| P122 | `karpal-verify/src/obligation.rs` | `+` | 22 | `+    pub fn constant(name: impl Into<String>, sort: Sort) -> Self {` | addition | declaration/symbol API added |
| P123 | `karpal-verify/src/obligation.rs` | `+` | 23 | `+    pub fn constant_defined(name: impl Into<String>, sort: Sort, body: Term) -> Self {` | addition | declaration/symbol API added |
| P124 | `karpal-verify/src/obligation.rs` | `+` | 24 | `+    pub fn function(name: impl Into<String>, parameters: Vec<Parameter>, result: Sort) -> Self {` | addition | declaration/symbol API added |
| P125 | `karpal-verify/src/obligation.rs` | `+` | 25 | `+    pub fn function_defined(` | addition | declaration/symbol API added |
| P126 | `karpal-verify/src/obligation.rs` | `+` | 26 | `+    pub fn arity(&self) -> usize {` | addition | declaration/symbol API added |
| P127 | `karpal-verify/src/obligation.rs` | `+` | 27 | `+pub enum Declaration {` | breaking | `Declaration` is now an enum |
| P128 | `karpal-verify/src/obligation.rs` | `+` | 28 | `+    pub fn variable(name: impl Into<String>, sort: Sort) -> Self {` | breaking | `Declaration` is now an enum |
| P129 | `karpal-verify/src/obligation.rs` | `+` | 29 | `+    pub fn name(&self) -> &str {` | addition | declaration/symbol API added |
| P130 | `karpal-verify/src/obligation.rs` | `+` | 30 | `+pub enum ObligationError {` | addition | `ObligationError` enum added |
| P131 | `karpal-verify/src/obligation.rs` | `-` | 5 | `-    pub fn with_decl(mut self, name: impl Into<String>, sort: Sort) -> Self {` | breaking | `Declaration` is now an enum |
| P132 | `karpal-verify/src/obligation.rs` | `+` | 31 | `+    pub fn with_variable(mut self, name: impl Into<String>, sort: Sort) -> Self {` | breaking | `Declaration` is now an enum |
| P133 | `karpal-verify/src/obligation.rs` | `+` | 32 | `+    pub fn with_decl(mut self, declaration: Declaration) -> Self {` | breaking | `Declaration` is now an enum |
| P134 | `karpal-verify/src/obligation.rs` | `+` | 33 | `+    pub fn with_symbol(self, declaration: SymbolDeclaration) -> Self {` | addition | declaration/symbol API added |
| P135 | `karpal-verify/src/obligation.rs` | `+` | 34 | `+    pub fn variables(&self) -> impl Iterator<Item = &Declaration> {` | addition | declaration/symbol API added |
| P136 | `karpal-verify/src/obligation.rs` | `+` | 35 | `+    pub fn symbols(&self) -> impl Iterator<Item = &SymbolDeclaration> {` | addition | declaration/symbol API added |
| P137 | `karpal-verify/src/obligation.rs` | `+` | 36 | `+    pub fn definitions_in_order(&self) -> Result<Vec<&SymbolDeclaration>, ObligationError> {` | addition | `Obligation::definitions_in_order` returns a symbol's defined bodies |
| P138 | `karpal-verify/src/obligation.rs` | `+` | 37 | `+    pub fn validate(&self) -> Result<(), ObligationError> {` | addition | declaration/symbol API added |
| P139 | `karpal-verify/src/obligation.rs` | `+` | 38 | `+    pub fn digest(&self) -> Result<String, ObligationError> {` | addition | `Obligation::digest()` is new and validating (U10) |
| P140 | `karpal-verify/src/obligation.rs` | `+` | 39 | `+    pub fn canonical(&self) -> String {` | breaking | obligation digest migrates to SHA-256 |
| P141 | `karpal-verify/src/obligation.rs` | `+` | 40 | `+    pub fn left_annihilator(` | addition | `Obligation::{left_annihilator, left_annihilator_in, right_annihilator, right_annihilator_in}` added |
| P142 | `karpal-verify/src/obligation.rs` | `+` | 41 | `+    pub fn left_annihilator_in(` | addition | `Obligation::{left_annihilator, left_annihilator_in, right_annihilator, right_annihilator_in}` added |
| P143 | `karpal-verify/src/obligation.rs` | `+` | 42 | `+    pub fn right_annihilator(` | addition | `Obligation::{left_annihilator, left_annihilator_in, right_annihilator, right_annihilator_in}` added |
| P144 | `karpal-verify/src/obligation.rs` | `+` | 43 | `+    pub fn right_annihilator_in(` | addition | `Obligation::{left_annihilator, left_annihilator_in, right_annihilator, right_annihilator_in}` added |
| P145 | `karpal-verify/src/proof_bridge.rs` | `+` | 1 | `+    pub fn witness_ref(&self) -> String {` | addition | `ProofEvidence::{witness_ref, certificate_notes}` made public |
| P146 | `karpal-verify/src/proof_bridge.rs` | `+` | 2 | `+    pub fn certificate_notes(&self) -> String {` | addition | `ProofEvidence::{witness_ref, certificate_notes}` made public |
| P147 | `karpal-verify/src/proof_bridge.rs` | `-` | 1 | `-    pub fn certificate<B: VerificationBackend>(` | breaking | `Certificate::from_obligation` and `ProofBridge::certificate` return `Result` |
| P148 | `karpal-verify/src/proof_bridge.rs` | `+` | 3 | `+    pub fn certificate(` | breaking | `Certificate::from_obligation` and `ProofBridge::certificate` return `Result` |
| P149 | `karpal-verify/src/report.rs` | `+` | 1 | `+pub struct BackendFailure {` | addition | summaries distinguish executed, unrun and failed (U14) |
| P150 | `karpal-verify/src/report.rs` | `+` | 2 | `+    pub backend: &'static str,` | addition | summaries distinguish executed, unrun and failed (U14) |
| P151 | `karpal-verify/src/report.rs` | `+` | 3 | `+    pub obligation_id: Option<usize>,` | addition | summaries distinguish executed, unrun and failed (U14) |
| P152 | `karpal-verify/src/report.rs` | `+` | 4 | `+    pub name: String,` | addition | summaries distinguish executed, unrun and failed (U14) |
| P153 | `karpal-verify/src/report.rs` | `+` | 5 | `+    pub reason: String,` | addition | `BackendFailure::reason` is new |
| P154 | `karpal-verify/src/report.rs` | `+` | 6 | `+pub enum SlotCheck {` | addition | `SlotCheck` and `check_slot`/`module_check` are new (U16) |
| P155 | `karpal-verify/src/report.rs` | `+` | 7 | `+pub enum RowOutcome {` | addition | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P156 | `karpal-verify/src/report.rs` | `+` | 8 | `+    pub fn as_str(self) -> &'static str {` | addition | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P157 | `karpal-verify/src/report.rs` | `+` | 9 | `+pub fn check_slot(` | addition | `SlotCheck` and `check_slot`/`module_check` are new (U16) |
| P158 | `karpal-verify/src/report.rs` | `+` | 10 | `+pub fn module_check(result: Option<&ExecutionResult>, bundle: &ObligationBundle) -> SlotCheck {` | addition | `SlotCheck` and `check_slot`/`module_check` are new (U16) |
| P159 | `karpal-verify/src/report.rs` | `+` | 11 | `+    pub obligation_id: usize,` | breaking | `ObligationReport` gains `obligation_id: usize` |
| P160 | `karpal-verify/src/report.rs` | `+` | 12 | `+    pub obligation: Obligation,` | breaking | `ObligationReport` gains `obligation_id: usize` |
| P161 | `karpal-verify/src/report.rs` | `+` | 13 | `+    pub fn unrun(&self) -> bool {` | addition | `ObligationReport::succeeded()` requires a trusted SMT success |
| P162 | `karpal-verify/src/report.rs` | `+` | 14 | `+    pub fn smt_check(&self) -> SlotCheck {` | addition | `ObligationReport::{smt_check, kani_check, lean_check}` |
| P163 | `karpal-verify/src/report.rs` | `+` | 15 | `+    pub fn kani_check(&self) -> SlotCheck {` | addition | `ObligationReport::{smt_check, kani_check, lean_check}` |
| P164 | `karpal-verify/src/report.rs` | `+` | 16 | `+    pub fn lean_check(&self) -> SlotCheck {` | addition | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P165 | `karpal-verify/src/report.rs` | `+` | 17 | `+    pub fn succeeded_for(&self, position: usize, obligation: &Obligation) -> bool {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P166 | `karpal-verify/src/report.rs` | `+` | 18 | `+    pub fn to_json(&self) -> String {` | addition | `ObligationReport::{to_json, to_markdown}` added |
| P167 | `karpal-verify/src/report.rs` | `+` | 19 | `+    pub fn to_markdown(&self) -> String {` | addition | `ObligationReport::{to_json, to_markdown}` added |
| P168 | `karpal-verify/src/report.rs` | `+` | 20 | `+    pub theorems: Vec<LeanTheorem>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P169 | `karpal-verify/src/report.rs` | `+` | 21 | `+    pub module_failure: Option<String>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P170 | `karpal-verify/src/report.rs` | `+` | 22 | `+    pub export_failure: Option<String>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P171 | `karpal-verify/src/report.rs` | `+` | 23 | `+    pub source_digest: Option<String>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P172 | `karpal-verify/src/report.rs` | `-` | 1 | `-pub struct VerificationReport {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P173 | `karpal-verify/src/report.rs` | `-` | 2 | `-    pub bundle_name: String,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P174 | `karpal-verify/src/report.rs` | `-` | 3 | `-    pub root: String,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P175 | `karpal-verify/src/report.rs` | `-` | 4 | `-    pub obligations: Vec<ObligationReport>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P176 | `karpal-verify/src/report.rs` | `-` | 5 | `-    pub lean_module: Option<ModuleReport>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P177 | `karpal-verify/src/report.rs` | `-` | 6 | `-    pub fn obligation_count(&self) -> usize {` | not-a-change | not-a-change: VerificationReport::obligation_count unchanged by the U25 report rewrite |
| P178 | `karpal-verify/src/report.rs` | `-` | 7 | `-    pub fn success_count(&self) -> usize {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P179 | `karpal-verify/src/report.rs` | `-` | 8 | `-    pub fn failure_count(&self) -> usize {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P180 | `karpal-verify/src/report.rs` | `-` | 9 | `-    pub fn is_success(&self) -> bool {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P181 | `karpal-verify/src/report.rs` | `-` | 10 | `-    pub fn to_json(&self) -> String {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P182 | `karpal-verify/src/report.rs` | `-` | 11 | `-    pub fn to_markdown(&self) -> String {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P183 | `karpal-verify/src/report.rs` | `-` | 12 | `-pub fn dry_run_report(bundle: &ObligationBundle, artifacts: &ArtifactBatch) -> VerificationReport {` | not-a-change | not-a-change: dry_run_report signature unchanged by the U25 report rewrite |
| P184 | `karpal-verify/src/report.rs` | `+` | 24 | `+pub struct VerificationReport {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P185 | `karpal-verify/src/report.rs` | `+` | 25 | `+    pub bundle_name: String,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P186 | `karpal-verify/src/report.rs` | `+` | 26 | `+    pub root: String,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P187 | `karpal-verify/src/report.rs` | `+` | 27 | `+    pub obligations: Vec<ObligationReport>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P188 | `karpal-verify/src/report.rs` | `+` | 28 | `+    pub lean_module: Option<ModuleReport>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P189 | `karpal-verify/src/report.rs` | `+` | 29 | `+    pub additional_failures: Vec<BackendFailure>,` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P190 | `karpal-verify/src/report.rs` | `+` | 30 | `+    pub fn obligation_count(&self) -> usize {` | not-a-change | not-a-change: VerificationReport::obligation_count unchanged by the U25 report rewrite |
| P191 | `karpal-verify/src/report.rs` | `+` | 31 | `+    pub fn lean_check_for(&self, obligation: &ObligationReport) -> SlotCheck {` | addition | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P192 | `karpal-verify/src/report.rs` | `+` | 32 | `+    pub fn executed_count(&self) -> usize {` | addition | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P193 | `karpal-verify/src/report.rs` | `+` | 33 | `+    pub fn success_count(&self) -> usize {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P194 | `karpal-verify/src/report.rs` | `+` | 34 | `+    pub fn failure_count(&self) -> usize {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P195 | `karpal-verify/src/report.rs` | `+` | 35 | `+    pub fn unrun_count(&self) -> usize {` | addition | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P196 | `karpal-verify/src/report.rs` | `+` | 36 | `+    pub fn failed_backend_details(&self) -> Vec<BackendFailure> {` | addition | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P197 | `karpal-verify/src/report.rs` | `+` | 37 | `+    pub fn failed_backends(&self) -> Vec<String> {` | addition | summaries distinguish executed, unrun and failed (U14) |
| P198 | `karpal-verify/src/report.rs` | `+` | 38 | `+    pub fn module_check(&self) -> SlotCheck {` | addition | `SlotCheck` and `check_slot`/`module_check` are new (U16) |
| P199 | `karpal-verify/src/report.rs` | `+` | 39 | `+    pub fn is_success(&self) -> bool {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P200 | `karpal-verify/src/report.rs` | `+` | 40 | `+    pub fn to_json(&self) -> String {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P201 | `karpal-verify/src/report.rs` | `+` | 41 | `+    pub fn to_markdown(&self) -> String {` | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| P202 | `karpal-verify/src/report.rs` | `+` | 42 | `+pub fn dry_run_report(bundle: &ObligationBundle, artifacts: &ArtifactBatch) -> VerificationReport {` | not-a-change | not-a-change: dry_run_report signature unchanged by the U25 report rewrite |
| P203 | `karpal-verify/src/runner.rs` | `+` | 1 | `+pub const OUTPUT_CAP: usize = 4 * 1024 * 1024;` | addition | `ExecutionResult::output_truncated` is new (U14) |
| P204 | `karpal-verify/src/runner.rs` | `+` | 2 | `+pub const SMT_REASON_UNKNOWN_VALUES: [&str; 4] = ["incomplete", "memout", "timeout", "unknown"];` | addition | SMT `(:reason-unknown …)` block holds exactly one allowed value (U17) |
| P205 | `karpal-verify/src/runner.rs` | `+` | 3 | `+    pub statuses: Vec<ExecutionStatus>,` | breaking | `SmtOutput` gains `statuses: Vec<ExecutionStatus>` |
| P206 | `karpal-verify/src/runner.rs` | `+` | 4 | `+    pub error_lines: Vec<String>,` | breaking | `SmtOutput` gains `statuses: Vec<ExecutionStatus>` |
| P207 | `karpal-verify/src/runner.rs` | `+` | 5 | `+    pub non_response_lines: Vec<String>,` | breaking | `SmtOutput` gains `non_response_lines` and `LeanOutput` gains `malformed_lines` |
| P208 | `karpal-verify/src/runner.rs` | `+` | 6 | `+pub enum SmtVerdict {` | addition | `SmtVerdict` (`Sat`, `Unsat`, `Unknown`, `Untrusted(String)`) |
| P209 | `karpal-verify/src/runner.rs` | `+` | 7 | `+    pub fn verdict(&self) -> SmtVerdict {` | addition | `SmtVerdict` (`Sat`, `Unsat`, `Unknown`, `Untrusted(String)`) |
| P210 | `karpal-verify/src/runner.rs` | `+` | 8 | `+    pub standalone_theorem_hits: Vec<String>,` | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P211 | `karpal-verify/src/runner.rs` | `+` | 9 | `+    pub sorry_count: usize,` | breaking | `LeanOutput` gains `sorry_count: usize` |
| P212 | `karpal-verify/src/runner.rs` | `+` | 10 | `+    pub malformed_lines: Vec<String>,` | breaking | `SmtOutput` gains `non_response_lines` and `LeanOutput` gains `malformed_lines` |
| P213 | `karpal-verify/src/runner.rs` | `+` | 11 | `+pub struct ExecutionResultFields {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P214 | `karpal-verify/src/runner.rs` | `+` | 12 | `+    pub plan: InvocationPlan,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P215 | `karpal-verify/src/runner.rs` | `+` | 13 | `+    pub status: ExecutionStatus,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P216 | `karpal-verify/src/runner.rs` | `+` | 14 | `+    pub stdout: String,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P217 | `karpal-verify/src/runner.rs` | `+` | 15 | `+    pub stderr: String,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P218 | `karpal-verify/src/runner.rs` | `+` | 16 | `+    pub exit_code: Option<i32>,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P219 | `karpal-verify/src/runner.rs` | `+` | 17 | `+    pub backend_version: Option<String>,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P220 | `karpal-verify/src/runner.rs` | `+` | 18 | `+    pub smt_output: Option<SmtOutput>,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P221 | `karpal-verify/src/runner.rs` | `+` | 19 | `+    pub lean_output: Option<LeanOutput>,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P222 | `karpal-verify/src/runner.rs` | `+` | 20 | `+    pub artifact_digest_at_execution: Option<String>,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P223 | `karpal-verify/src/runner.rs` | `+` | 21 | `+    pub output_truncated: bool,` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P224 | `karpal-verify/src/runner.rs` | `+` | 22 | `+pub enum ExecutionAuthority {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P225 | `karpal-verify/src/runner.rs` | `+` | 23 | `+    pub artifact_digest_at_execution: Option<String>,` | breaking | `ExecutionResult` gains `artifact_digest_at_execution |
| P226 | `karpal-verify/src/runner.rs` | `+` | 24 | `+    pub output_truncated: bool,` | breaking | `ExecutionResult::output_truncated` is new (U14) |
| P227 | `karpal-verify/src/runner.rs` | `+` | 25 | `+    pub fn from_fields(fields: ExecutionResultFields) -> Self {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P228 | `karpal-verify/src/runner.rs` | `+` | 26 | `+    pub unsafe fn from_observed_fields(` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P229 | `karpal-verify/src/runner.rs` | `+` | 27 | `+    pub fn fields(&self) -> ExecutionResultFields {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P230 | `karpal-verify/src/runner.rs` | `+` | 28 | `+    pub fn is_observed(&self) -> bool {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P231 | `karpal-verify/src/runner.rs` | `+` | 29 | `+    pub fn observation_matches(&self) -> bool {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P232 | `karpal-verify/src/runner.rs` | `+` | 30 | `+    pub fn authority(&self) -> ExecutionAuthority {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P233 | `karpal-verify/src/runner.rs` | `+` | 31 | `+    pub fn rejection_reason(&self) -> Option<&str> {` | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P234 | `karpal-verify/src/runner.rs` | `-` | 1 | `-    pub fn certificate_for_obligation(&self, obligation: &str) -> Option<Certificate> {` | breaking | trust and identity hardening (U5b) |
| P235 | `karpal-verify/src/runner.rs` | `+` | 32 | `+    pub fn is_trusted_success(&self) -> bool {` | breaking | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P236 | `karpal-verify/src/runner.rs` | `+` | 33 | `+    pub fn parsed_smt_output(&self) -> Option<SmtOutput> {` | addition | stored parse cache that contradicts the transcript |
| P237 | `karpal-verify/src/runner.rs` | `+` | 34 | `+    pub fn parsed_lean_output(&self) -> Option<LeanOutput> {` | addition | stored parse cache that contradicts the transcript |
| P238 | `karpal-verify/src/runner.rs` | `+` | 35 | `+    pub fn belongs_to(&self, plan: &InvocationPlan) -> bool {` | addition | trust and identity hardening (U5b) |
| P239 | `karpal-verify/src/runner.rs` | `+` | 36 | `+    pub fn certificate_for(` | breaking | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P240 | `karpal-verify/src/runner.rs` | `-` | 2 | `-pub struct LocalProcessRunner;` | breaking | `LocalProcessRunner` is no longer a unit struct |
| P241 | `karpal-verify/src/runner.rs` | `+` | 37 | `+pub struct LocalProcessRunner {` | breaking | `LocalProcessRunner` is no longer a unit struct |
| P242 | `karpal-verify/src/runner.rs` | `+` | 38 | `+    pub fn new() -> Self {` | addition | `LocalProcessRunner` is no longer a unit struct |
| P243 | `karpal-verify/src/runner.rs` | `+` | 39 | `+    pub fn with_deadline(mut self, per_process: core::time::Duration) -> Self {` | addition | `LocalProcessRunner` is no longer a unit struct |
| P244 | `karpal-verify/src/runner.rs` | `-` | 3 | `-pub fn parse_smt_output(stdout: &str) -> SmtOutput {` | breaking | `parse_smt_output` takes a second `stderr` parameter |
| P245 | `karpal-verify/src/runner.rs` | `-` | 4 | `-pub fn parse_smt_status(stdout: &str) -> Option<ExecutionStatus> {` | breaking | `parse_smt_status` behavior-only migration (U36): `parse_smt_status("sat\nunsat")` base `Some(Unsat)` -> final HEAD `Some(Sat)`; `parse_smt_status("unsupported")` base `None` -> final HEAD `Some(Unknown)` |
| P246 | `karpal-verify/src/runner.rs` | `-` | 5 | `-    pub fn error_count(&self) -> usize {` | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P247 | `karpal-verify/src/runner.rs` | `-` | 6 | `-    pub fn theorem_diagnostics<'a>(&'a self, theorem: &LeanTheorem) -> Vec<&'a LeanDiagnostic> {` | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P248 | `karpal-verify/src/runner.rs` | `-` | 7 | `-    pub fn has_theorem_failure(&self, theorem: &LeanTheorem) -> bool {` | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P249 | `karpal-verify/src/runner.rs` | `-` | 8 | `-pub fn parse_lean_output(stdout: &str, stderr: &str) -> LeanOutput {` | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P250 | `karpal-verify/src/runner.rs` | `+` | 40 | `+pub fn parse_smt_output(stdout: &str, stderr: &str) -> SmtOutput {` | breaking | `parse_smt_output` takes a second `stderr` parameter |
| P251 | `karpal-verify/src/runner.rs` | `+` | 41 | `+pub fn parse_smt_status(stdout: &str) -> Option<ExecutionStatus> {` | breaking | `parse_smt_status` behavior-only migration (U36): `parse_smt_status("sat\nunsat")` base `Some(Unsat)` -> final HEAD `Some(Sat)`; `parse_smt_status("unsupported")` base `None` -> final HEAD `Some(Unknown)` |
| P252 | `karpal-verify/src/runner.rs` | `+` | 42 | `+    pub fn error_count(&self) -> usize {` | breaking | Lean JSON diagnostic lines must be complete top-level records (U17) |
| P253 | `karpal-verify/src/runner.rs` | `+` | 43 | `+    pub fn malformed_count(&self) -> usize {` | addition | Lean JSON diagnostic lines must be complete top-level records (U17) |
| P254 | `karpal-verify/src/runner.rs` | `+` | 44 | `+    pub fn theorem_diagnostics<'a>(&'a self, theorem: &LeanTheorem) -> Vec<&'a LeanDiagnostic> {` | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P255 | `karpal-verify/src/runner.rs` | `+` | 45 | `+    pub fn theorem_diagnostics_in_module<'a>(` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P256 | `karpal-verify/src/runner.rs` | `+` | 46 | `+    pub fn has_theorem_failure(&self, theorem: &LeanTheorem) -> bool {` | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P257 | `karpal-verify/src/runner.rs` | `+` | 47 | `+    pub fn has_theorem_failure_in_module(&self, module_name: &str, theorem: &LeanTheorem) -> bool {` | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P258 | `karpal-verify/src/runner.rs` | `+` | 48 | `+pub fn parse_lean_output(stdout: &str, stderr: &str) -> LeanOutput {` | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| P259 | `karpal-verify/src/session.rs` | `-` | 1 | `-    pub fn dry_run_report(&self) -> VerificationReport {` | breaking | `VerificationSession::dry_run_report` returns `io::Result<VerificationReport>` |
| P260 | `karpal-verify/src/session.rs` | `+` | 1 | `+    pub fn dry_run_report(&self) -> io::Result<VerificationReport> {` | breaking | `VerificationSession::dry_run_report` returns `io::Result<VerificationReport>` |
| P261 | `karpal-verify/src/signature.rs` | `-` | 1 | `-    pub fn require_binary(&self, role: &str) -> &str {` | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| P262 | `karpal-verify/src/signature.rs` | `+` | 1 | `+    pub fn try_binary(&self, role: &str) -> Result<&str, SignatureError> {` | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| P263 | `karpal-verify/src/signature.rs` | `-` | 2 | `-    pub fn require_unary(&self, role: &str) -> &str {` | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| P264 | `karpal-verify/src/signature.rs` | `+` | 2 | `+    pub fn try_unary(&self, role: &str) -> Result<&str, SignatureError> {` | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| P265 | `karpal-verify/src/signature.rs` | `-` | 3 | `-    pub fn require_constant(&self, role: &str) -> &str {` | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| P266 | `karpal-verify/src/signature.rs` | `+` | 3 | `+    pub fn try_constant(&self, role: &str) -> Result<&str, SignatureError> {` | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| P267 | `karpal-verify/src/signature.rs` | `+` | 4 | `+pub enum SignatureError {` | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| P268 | `karpal-verify/src/smt.rs` | `-` | 1 | `-    pub fn export(obligation: &Obligation) -> String {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P269 | `karpal-verify/src/smt.rs` | `+` | 1 | `+    pub fn export(obligation: &Obligation) -> Result<String, ObligationError> {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P270 | `karpal-verify/src/smt.rs` | `-` | 2 | `-    pub fn export_bundle(bundle: &ObligationBundle) -> Vec<(String, String)> {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P271 | `karpal-verify/src/smt.rs` | `+` | 2 | `+    pub fn export_bundle(` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P272 | `karpal-verify/src/smt.rs` | `-` | 3 | `-pub fn export_obligation(obligation: &Obligation) -> String {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P273 | `karpal-verify/src/smt.rs` | `+` | 3 | `+pub fn export_obligation(obligation: &Obligation) -> Result<String, ObligationError> {` | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| P274 | `karpal-verify/src/trust.rs` | `+` | 1 | `+pub enum TrustError {` | breaking | `ExecutionResult` construction is sealed behind receipt/authority fields |
| P275 | `karpal-verify/src/trust.rs` | `+` | 2 | `+    pub fn matches_obligation(&self, obligation: &Obligation) -> Result<(), TrustError> {` | addition | trust boundary and proof bridge hardened (U9) |
| P276 | `karpal-verify/src/trust.rs` | `+` | 3 | `+    pub unsafe fn assume_checked(` | addition | trust boundary and proof bridge hardened (U9) |

## Test/fixture rows (19, not public API)

| key | file | side | occ | line | kind | destination |
|---|---|---|---:|---|---|---|
| F01 | `karpal-verify/tests/common/mod.rs` | `+` | 1 | `+pub enum Value {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F02 | `karpal-verify/tests/common/mod.rs` | `+` | 2 | `+pub type Uninterpreted<'a> = dyn Fn(&str, &[Value]) -> Option<Value> + 'a;` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F03 | `karpal-verify/tests/common/mod.rs` | `+` | 3 | `+pub fn eval_term(` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F04 | `karpal-verify/tests/common/mod.rs` | `+` | 4 | `+pub fn law_holds(` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F05 | `karpal-verify/tests/common/mod.rs` | `+` | 5 | `+pub mod kani_shim {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F06 | `karpal-verify/tests/common/mod.rs` | `+` | 6 | `+    pub fn compile(source: &str, harness_name: &str, label: &str) -> Result<(), String> {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F07 | `karpal-verify/tests/common/mod.rs` | `+` | 7 | `+    pub fn compile_and_run(source: &str, harness_name: &str, label: &str) -> Result<(), String> {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F08 | `karpal-verify/tests/common/sh.rs` | `+` | 1 | `+pub struct DataDir {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F09 | `karpal-verify/tests/common/sh.rs` | `+` | 2 | `+pub fn acquire() -> DataDir {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F10 | `karpal-verify/tests/common/sh.rs` | `+` | 3 | `+pub fn cleanup() {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F11 | `karpal-verify/tests/common/sh.rs` | `+` | 4 | `+pub fn sh_tool(script: &str) -> PathBuf {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F12 | `karpal-verify/tests/common/sh.rs` | `+` | 5 | `+pub fn data_file(content: &str) -> (PathBuf, String) {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F13 | `karpal-verify/tests/common/sh.rs` | `+` | 6 | `+pub fn plan_on(kind: CommandKind, tool: &Path) -> InvocationPlan {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F14 | `karpal-verify/tests/kani_soundness.rs` | `+` | 1 | `+    pub trait AnyKani: Sized {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F15 | `karpal-verify/tests/kani_soundness.rs` | `+` | 2 | `+    pub fn any<T: AnyKani>() -> T {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F16 | `karpal-verify/tests/kani_soundness.rs` | `+` | 3 | `+    pub fn assume(condition: bool) {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F17 | `karpal-verify/tests/kani_soundness.rs` | `+` | 4 | `+    pub fn assert(condition: bool, message: &str) {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F18 | `karpal-verify/tests/kani_soundness.rs` | `+` | 5 | `+    pub fn compile(source: &str, harness_name: &str, label: &str) -> Result<(), String> {` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |
| F19 | `karpal-verify/tests/kani_soundness.rs` | `+` | 6 | `+    pub fn compile_and_run(` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |

## Non-regex API inventory (multiline signatures, variants/payloads, trait impls, root exports)

These groups are outside the `^[+-]\s*pub` extract; each still resolves to an existing `[Unreleased]` CHANGELOG bullet or explicit reason.

| id | group | location / evidence | classification | destination |
|---|---|---|---|---|
| NR01 | Term::Arith exhaustive matches | obligation.rs::Term | breaking | `Term::Arith { op: ArithOp, args }` is a new variant |
| NR02 | fallible law `_in` methods | obligation.rs direct `_in` constructors | breaking | signature-driven law `_in` methods return `Result<Self, ObligationError>` |
| NR03 | Signature require_* -> try_* | signature.rs require_*/try_* | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| NR04 | six changed bundle constructors | bundle.rs constructors | breaking | six bundle constructors take explicit carrier |
| NR05 | identity/inverse row names | bundle.rs law rows | breaking | bundle law row names changed |
| NR06 | law labels and counts | obligation.rs property labels / bundle.rs counts | breaking | law property labels and bundle counts changed |
| NR07 | GPU carriers | gpu.rs builders | breaking | GPU obligation carriers are `Int` variables |
| NR08 | v2 canonical digest migration | obligation.rs digest/canonical | breaking | obligation digest migrates to SHA-256 |
| NR09 | artifact writer/dry-run return-type lines (pub fn lines unchanged) | artifact.rs writers | breaking | artifact writers return `Result<ArtifactBatch, ArtifactError>` |
| NR10 | session dry_run_report return | session.rs::VerificationSession::dry_run_report | breaking | `VerificationSession::dry_run_report` returns `io::Result<VerificationReport>` |
| NR11 | extra parse_smt_output parameter | runner.rs::parse_smt_output | breaking | `parse_smt_output` takes a second `stderr` parameter |
| NR12 | unit LocalProcessRunner removal | runner.rs::LocalProcessRunner | breaking | `LocalProcessRunner` is no longer a unit struct |
| NR13 | ArtifactRecord literal break | artifact.rs::ArtifactRecord | breaking | `ArtifactRecord` gains `id: Option<usize>` |
| NR14 | ObligationReport literal break | report.rs::ObligationReport | breaking | `ObligationReport` gains `obligation_id: usize` |
| NR15 | InvocationPlan obligation_id literal break | command.rs::InvocationPlan | breaking | `InvocationPlan` gains `obligation_id |
| NR16 | ExecutionResult artifact_digest_at_execution literal break | runner.rs::ExecutionResult | breaking | `ExecutionResult` gains `artifact_digest_at_execution |
| NR17 | SmtOutput status/error fields literal break | runner.rs::SmtOutput | breaking | `SmtOutput` gains `statuses: Vec<ExecutionStatus>` |
| NR18 | `*_with_prelude` multiline signatures (pub fn line unchanged, return changed to Result) | export.rs / lean.rs *_with_prelude | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| NR19 | `Certificate::from_obligation` multiline signature return changed to Result | trust.rs::Certificate::from_obligation | breaking | `Certificate::from_obligation` and `ProofBridge::certificate` return `Result` |
| NR20 | `impl Hash for Term` | obligation.rs::impl Hash for Term | addition | `Hash` for `Term` is new and iterative |
| NR21 | `impl Drop for Term` | obligation.rs::impl Drop for Term | breaking | `Term` implements `Drop` |
| NR22 | iterative `Clone`/`Debug`/`PartialEq`/`Eq` for Term | obligation.rs Term trait impls | breaking | `Hash` for `Term` is new and iterative |
| NR23 | actual root export: `ArtifactKind` | lib.rs artifact re-exports (ArtifactRecord was already exported at base) | addition | `ArtifactKind` (`Smt`, `Lean`, `Kani`) and `ArtifactBatch::{record, plan}` added |
| NR24 | actual root export: command `InvocationError`/`PlanBinding` | lib.rs command re-exports | breaking | checking-invocation grammar, owned project staging and layout containment |
| NR25 | actual root export: `Declaration` | lib.rs declaration re-export | breaking | `Declaration` is now an enum |
| NR26 | law-marker root-export correction: root exports HasIdentity, LeftDistributes, RightDistributes, LeftAnnihilates, RightAnnihilates; HasLeftIdentity/HasRightIdentity module-only | lib.rs obligation re-export list | breaking | law marker structs |
| NR27 | actual root export: `ExecutionAuthority` | lib.rs runner re-exports | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| NR28 | actual root export: `report::RowOutcome` is module-only (not root re-exported) | lib.rs report re-exports | addition | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| NR29 | actual root export: `json` items are module-only except `escape_json_string` alias | lib.rs json/module exports | addition | `json` module (`escape_string`, `string`) |
| NR30 | actual root export: `OUTPUT_CAP` | lib.rs runner re-exports | addition | `ExecutionResult::output_truncated` is new (U14) |
| NR31 | `ExecutionRejection` is `pub(crate)` and `ObservedExecution` private (not exported API; visible via rejection_reason / TrustError::Rejected) | runner.rs private receipt/rejection | breaking | `ExecutionResult` construction is sealed behind receipt/authority fields |
| NR32 | `CheckingInvocation` is an `ExecutionAuthority` variant | runner.rs::ExecutionAuthority::CheckingInvocation | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| NR33 | `PlanBinding` / `InvocationPlan.binding` accessor and field | command.rs::PlanBinding and InvocationPlan | breaking | export-derived `PlanBinding` replaces caller-settable plan digests |
| NR34 | `InvocationError::{NonUtf8Path, UnsupportedDriver, UnsupportedArguments}` variants | command.rs::InvocationError | breaking | checking-invocation grammar, owned project staging and layout containment |
| NR35 | `ArtifactError::{NonUtf8Path, InvalidLayout}` variants | artifact.rs::ArtifactError | breaking | checking-invocation grammar, owned project staging and layout containment |
| NR36 | `TrustError::{Unbound, Rejected, Unobserved, ExecutionChanged, NotChecking}` variants and Display | trust.rs::TrustError | breaking | `ExecutionResult` construction is sealed behind receipt/authority fields |
| NR37 | JSON error/work types and variants | json.rs::{JsonRecordError, JsonObjectWork, JsonWorkReport, JSON_MAX_DEPTH} | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| NR38 | `LeanOutput::standalone_theorem_hits` | runner.rs::LeanOutput | breaking | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| NR39 | module-aware Lean output methods | runner.rs::{theorem_diagnostics_in_module, has_theorem_failure_in_module} | addition | strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution |
| NR40 | report refusal fields | report.rs::{ModuleReport.module_failure/export_failure/source_digest, VerificationReport.additional_failures} | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| NR41 | `InvalidLayout`, `UnsupportedArguments`, role grammar, `lean_in_project`, binding accessors, owned project staging and deadline behavior | artifact.rs / command.rs / runner.rs (U26) | breaking | checking-invocation grammar, owned project staging and layout containment |
| NR42 | Lean alias/identifier/Int/Bool/Real/Named behavior | lean.rs / export.rs (U28) | breaking | Lean identifiers are quoted, non-lossy and strictly validated |
| NR43 | SMT collision, Kani opaque/identifier/grouping/assumptions, per-row artifact skip | smt.rs / kani.rs / artifact.rs (U29) | breaking | SMT collision preflight, Kani typed refusals/assumptions/grouping |
| NR44 | immediate `_in` validation, changed error precedence, test-only strict child traversal | obligation.rs / tests/common/mod.rs (U30) | breaking | direct `_in` constructors validate immediately |
| NR45 | `Term` Drop source-break migration (owned field move E0509) | obligation.rs::impl Drop for Term; fixtures term_move.rs / term_borrowed.rs | breaking | `Term` implements `Drop` |
| NR46 | actual root export: `SmtVerdict` | lib.rs runner re-exports | addition | `SmtVerdict` (`Sat`, `Unsat`, `Unknown`, `Untrusted(String)`) |
| NR47 | actual root export: `BackendFailure` | lib.rs report re-exports | addition | summaries distinguish executed, unrun and failed (U14) |
| NR48 | actual root export: `SlotCheck`, `check_slot`, `module_check` | lib.rs report re-exports | addition | `SlotCheck` and `check_slot`/`module_check` are new (U16) |
| NR49 | actual root export: `SignatureError` | lib.rs signature re-exports | breaking | `AlgebraicSignature::require_*` is replaced by fallible `try_*` |
| NR50 | actual root export: `TrustError` | lib.rs trust re-exports | breaking | `ExecutionResult` construction is sealed behind receipt/authority fields |
| NR51 | actual root export: `ArtifactError` | lib.rs artifact re-exports | breaking | artifact writers return `Result<ArtifactBatch, ArtifactError>` |
| NR52 | actual root export: `Parameter`, `SymbolDeclaration` | lib.rs obligation re-exports | addition | declaration/symbol API added |
| NR53 | actual root export: `ArithOp` | lib.rs obligation re-exports | addition | `ArithOp` (`Add`, `Sub`, `Mul`, `Neg`) |
| NR54 | actual root export: `ObligationError` | lib.rs obligation re-exports | addition | `ObligationError` enum added |
| NR55 | actual root export: `ModuleReport`, `VerificationReport`, `execute_report`, `dry_run_report` | lib.rs report re-exports | breaking | `ModuleReport` and `VerificationReport` are struct-literal breaks |
| NR56 | actual root export: `Lean4`, `LeanExport`, `LeanPrelude`, `LeanTheorem`, `export_with_prelude` | lib.rs lean re-exports | breaking | SMT, Lean and Kani exporters return `Result<_, ObligationError>` |
| NR57 | actual root export: `ExecutionResultFields` | lib.rs runner re-exports | addition | `ExecutionResult` construction is sealed behind receipt/authority fields |
| NR58 | `LeanDriver` gains `Copy` | command.rs::LeanDriver derive | addition | trait derives: `Sort` gains `PartialOrd` and `Ord` |
| NR59 | `Sort` derives `PartialOrd` and `Ord` | obligation.rs::Sort derive | addition | trait derives: `Sort` gains `PartialOrd` and `Ord` |
| NR60 | `InvocationError` payloads and conversions | command.rs::InvocationError variants/Display/Error | breaking | error payloads and conversions |
| NR61 | `ArtifactError` payloads and conversions | artifact.rs::ArtifactError variants + From<io::Error>/From<InvocationError> | breaking | error payloads and conversions |
| NR62 | `ObligationError`/`SignatureError` payloads and conversions | obligation.rs::ObligationError + From<SignatureError>; signature.rs::SignatureError | breaking | error payloads and conversions |
| NR63 | `ProofBridge::certificate` signature/return change | proof_bridge.rs::ProofBridge::certificate | breaking | `Certificate::from_obligation` and `ProofBridge::certificate` return `Result` |
| NR64 | error Display/Error trait impls and TrustError payloads: TrustError::Invalid(ObligationError), TrustError::Mismatch { expected: String, found: Option<String> }, TrustError::ArtifactMismatch { expected: String, found: Option<String> } | command/artifact/obligation/signature/trust Display+Error; ArtifactError From<std::io::Error> + From<InvocationError>; ObligationError From<SignatureError>; LeanTheorem From<&Obligation> | breaking | error payloads and conversions |

### Explicit non-change / private/not-exported notes

- Re-export list regrouping rows (`lib.rs` `pub use ...::{` lines) are `not-a-change`; their newly exported members are checked in the non-regex root-export rows and map to their defining bullets.
- `ExecutionRejection` is `pub(crate)` and `ObservedExecution` is private: they are not exported API. Their externally visible effects are `ExecutionResult::rejection_reason()` (`foreign plan` / wrong-subject reason), `TrustError::Rejected { reason }` precedence, and report rejection checks; mapped to the U24 migration bullet.
- `report::RowOutcome` is public at `karpal_verify::report::RowOutcome`, not re-exported at the crate root; `json::{JsonRecordError, JsonObjectWork, JsonWorkReport, key_comparison_bound, decode_*}` are public at `karpal_verify::json`, not root re-exports. Actual root exports are the `pub use` list in `karpal-verify/src/lib.rs` and `karpal-std/src/lib.rs`.
- `CheckingInvocation` is an `ExecutionAuthority` variant, not a standalone root item. `UnsupportedDriver`/`NonUtf8Path` are `InvocationError` variants (and `ArtifactError::NonUtf8Path` is the distinct record-path variant). `ArtifactRecord` was already a crate-root export at base `2453b82`; only `ArtifactKind` and `ArtifactError` are new artifact root exports. The five actual new law-marker root exports are `HasIdentity`, `LeftDistributes`, `RightDistributes`, `LeftAnnihilates` and `RightAnnihilates`; `HasLeftIdentity`/`HasRightIdentity` remain module-only.
- `tests/common/mod.rs` strict child traversal is explicitly test-only, not a new public runtime contract; recorded in the U30 bullet.
