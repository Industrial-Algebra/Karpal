# U23 — `api` line → CHANGELOG mapping

Oracle: `/tmp/verify-r4-astra-evidence/extra.WkdgOg/api` (181 lines). `kind` is `breaking`, `addition`, or `not-a-change`.
`new C#`/`new A#` refer to the U23-added bullets in `CHANGELOG.md` under `### Changed (0.10 audit)` / `### Added (0.10 audit)`; `Existing ...` refer to bullets that were already under `[Unreleased]` before U23. Line numbers in `CHANGELOG.md` are intentionally not used because the merge with U18/U19/U20 shifts them.

Counts: **breaking 94**, **addition 81**, **not-a-change 6**.

## `api` lines (1–181)

| # | `api` line | kind | CHANGELOG destination / reason |
|---:|---|---|---|
| 1 | `+pub enum ArtifactError {` | breaking | Changed: artifact writers return Result<ArtifactBatch, ArtifactError> (new C1) |
| 2 | `+pub enum ArtifactKind {` | addition | Added: ArtifactKind + ArtifactBatch::{record,plan} (new A1) |
| 3 | `+    pub id: Option<usize>,` | breaking | Changed: ArtifactRecord gains id/kind (new C2) |
| 4 | `+    pub kind: ArtifactKind,` | breaking | Changed: ArtifactRecord gains id/kind (new C2) |
| 5 | `+    pub fn record(&self, kind: ArtifactKind, id: usize) -> Option<&ArtifactRecord> {` | addition | Added: ArtifactKind + ArtifactBatch::{record,plan} (new A1) |
| 6 | `+    pub fn plan(&self, kind: crate::CommandKind, id: usize) -> Option<&InvocationPlan> {` | addition | Added: ArtifactKind + ArtifactBatch::{record,plan} (new A1) |
| 7 | `+    pub fn validate(&self) -> Result<(), ArtifactError> {` | addition | Existing Changed (U14): ArtifactLayout::validate + ArtifactError::{NonUtf8Dir,Invocation} |
| 8 | `+    pub fn validate(&self) -> Result<(), ObligationError> {` | addition | Added: ObligationBundle::validate (new A2) |
| 9 | `-    pub fn monoid(name: impl Into<String>, origin: Origin, signature: &AlgebraicSignature) -> Self {` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 10 | `+    pub fn semigroup_in(` | addition | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 11 | `+    pub fn monoid(` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 12 | `+    pub fn monoid_in(` | addition | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 13 | `-    pub fn group(name: impl Into<String>, origin: Origin, signature: &AlgebraicSignature) -> Self {` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 14 | `+    pub fn group(` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 15 | `-    pub fn semiring(` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 16 | `+    pub fn group_in(` | addition | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 17 | `+    pub fn semiring(` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 18 | `+    pub fn semiring_in(` | addition | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 19 | `-    pub fn ring(name: impl Into<String>, origin: Origin, signature: &AlgebraicSignature) -> Self {` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 20 | `+    pub fn ring(` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 21 | `+    pub fn ring_in(` | addition | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 22 | `+    pub fn lattice(` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 23 | `-    pub fn lattice(` | breaking | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 24 | `+    pub fn lattice_in(` | addition | Changed: six bundle constructors explicit signature; *_in fallible (new C3) |
| 25 | `+pub enum InvocationError {` | breaking | Existing Changed (U14): InvocationPlan::{smt,lean,kani} return Result + InvocationError |
| 26 | `+    pub obligation_id: Option<usize>,` | breaking | Changed: InvocationPlan gains obligation_id/statement_digest/artifact_digest (new C4) |
| 27 | `+    pub statement_digest: Option<String>,` | breaking | Changed: InvocationPlan gains obligation_id/statement_digest/artifact_digest (new C4) |
| 28 | `+    pub artifact_digest: Option<String>,` | breaking | Changed: InvocationPlan gains obligation_id/statement_digest/artifact_digest (new C4) |
| 29 | `+    pub theorem_digests: Vec<String>,` | breaking | Existing Changed (U10): InvocationPlan::theorem_digests new field |
| 30 | `+    pub fn with_obligation_id(mut self, obligation_id: usize) -> Self {` | addition | Added: InvocationPlan with_* binders (new A3) |
| 31 | `+    pub fn with_statement_digest(mut self, digest: impl Into<String>) -> Self {` | addition | Added: InvocationPlan with_* binders (new A3) |
| 32 | `+    pub fn with_artifact_digest(mut self, digest: impl Into<String>) -> Self {` | addition | Added: InvocationPlan with_* binders (new A3) |
| 33 | `+    pub fn with_theorem_digests(mut self, digests: Vec<String>) -> Self {` | addition | Added: InvocationPlan with_* binders (new A3) |
| 34 | `-    pub fn smt(config: &SmtConfig, script: impl AsRef<Path>) -> Self {` | breaking | Existing Changed (U14): InvocationPlan::{smt,lean,kani} return Result + InvocationError |
| 35 | `+    pub fn smt(config: &SmtConfig, script: impl AsRef<Path>) -> Result<Self, InvocationError> {` | breaking | Existing Changed (U14): InvocationPlan::{smt,lean,kani} return Result + InvocationError |
| 36 | `-    pub fn lean(config: &LeanConfig, module: impl AsRef<Path>) -> Self {` | breaking | Existing Changed (U14): InvocationPlan::{smt,lean,kani} return Result + InvocationError |
| 37 | `+    pub fn lean(config: &LeanConfig, module: impl AsRef<Path>) -> Result<Self, InvocationError> {` | breaking | Existing Changed (U14): InvocationPlan::{smt,lean,kani} return Result + InvocationError |
| 38 | `-    pub fn kani(config: &KaniConfig, harness: impl AsRef<Path>, harness_name: &str) -> Self {` | breaking | Existing Changed (U14): InvocationPlan::{smt,lean,kani} return Result + InvocationError |
| 39 | `+    pub fn kani(` | breaking | Existing Changed (U14): InvocationPlan::{smt,lean,kani} return Result + InvocationError |
| 40 | `-pub fn export_smt_bundle(bundle: &ObligationBundle) -> Vec<(String, String)> {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 41 | `+pub fn export_smt_bundle(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 42 | `-pub fn export_lean_bundle(module_name: &str, bundle: &ObligationBundle) -> String {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 43 | `+pub fn export_lean_bundle(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 44 | `-pub fn export_lean_bundle_structured(module_name: &str, bundle: &ObligationBundle) -> LeanExport {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 45 | `+pub fn export_lean_bundle_structured(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 46 | `-pub fn export_smt_batch(obligations: &[Obligation]) -> Vec<(String, String)> {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 47 | `+pub fn export_smt_batch(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 48 | `+pub fn sha256_hex(bytes: &[u8]) -> String {` | addition | Added: hash module + sha256_hex (new A4) |
| 49 | `+pub fn escape_string(s: &str) -> String {` | addition | Added: json module escape_string/string + escape_json_string alias (new A5) |
| 50 | `+pub fn string(s: &str) -> String {` | addition | Added: json module escape_string/string + escape_json_string alias (new A5) |
| 51 | `+pub fn decode_json_string_value(line: &str, key: &str) -> Option<String> {` | addition | Existing Changed (U11): json::decode_json_string_value added |
| 52 | `-pub fn export_kani_harness(obligation: &Obligation) -> KaniHarness {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 53 | `+pub fn export_kani_harness(obligation: &Obligation) -> Result<KaniHarness, ObligationError> {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 54 | `-pub fn export_kani_bundle(bundle: &ObligationBundle) -> Vec<KaniHarness> {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 55 | `+pub fn export_kani_bundle(bundle: &ObligationBundle) -> Result<Vec<KaniHarness>, ObligationError> {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 56 | `-    pub fn export_module(module_name: &str, obligations: &[Obligation]) -> String {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 57 | `+    pub fn export_module(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 58 | `-    pub fn export(module_name: &str, obligations: &[Obligation]) -> LeanExport {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 59 | `+    pub fn export(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 60 | `-    pub fn export_bundle(module_name: &str, bundle: &ObligationBundle) -> String {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 61 | `+    pub fn export_bundle(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 62 | `-    pub fn export_bundle_structured(module_name: &str, bundle: &ObligationBundle) -> LeanExport {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 63 | `+    pub fn export_bundle_structured(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 64 | `-pub fn export(module_name: &str, obligations: &[Obligation]) -> LeanExport {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 65 | `+pub fn export(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 66 | `-pub fn export_module(module_name: &str, obligations: &[Obligation]) -> String {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 67 | `+pub fn export_module(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 68 | `+pub mod hash;` | addition | Added: hash module + sha256_hex (new A4) |
| 69 | `+pub mod json;` | addition | Added: json module escape_string/string + escape_json_string alias (new A5) |
| 70 | `-pub use command::{CommandKind, InvocationPlan, KaniConfig, LeanConfig, LeanDriver, SmtConfig};` | not-a-change | Not a change: re-export list regrouping only (new items documented at definitions) |
| 71 | `+pub use command::{` | not-a-change | Not a change: re-export list regrouping only (new items documented at definitions) |
| 72 | `+pub use json::escape_string as escape_json_string;` | addition | Added: json module escape_string/string + escape_json_string alias (new A5) |
| 73 | `-pub use obligation::{Declaration, Obligation, Origin, ProofDialect, Sort, Term, VerificationTier};` | not-a-change | Not a change: re-export list regrouping only (new items documented at definitions) |
| 74 | `+pub use obligation::{` | not-a-change | Not a change: re-export list regrouping only (new items documented at definitions) |
| 75 | `-pub use signature::{AlgebraicSignature, BinarySymbol, ConstantSymbol, UnarySymbol};` | not-a-change | Not a change: re-export list regrouping only (new items documented at definitions) |
| 76 | `+pub use signature::{` | not-a-change | Not a change: re-export list regrouping only (new items documented at definitions) |
| 77 | `+pub struct HasLeftIdentity;` | addition | Added: law marker structs (new A6) |
| 78 | `+pub struct HasRightIdentity;` | addition | Added: law marker structs (new A6) |
| 79 | `+pub struct HasIdentity;` | addition | Added: law marker structs (new A6) |
| 80 | `+pub struct LeftDistributes;` | addition | Added: law marker structs (new A6) |
| 81 | `+pub struct RightDistributes;` | addition | Added: law marker structs (new A6) |
| 82 | `+pub struct LeftAnnihilates;` | addition | Added: law marker structs (new A6) |
| 83 | `+pub struct RightAnnihilates;` | addition | Added: law marker structs (new A6) |
| 84 | `-pub struct Declaration {` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 85 | `-    pub name: String,` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 86 | `-    pub sort: Sort,` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 87 | `-    pub fn new(name: impl Into<String>, sort: Sort) -> Self {` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 88 | `+pub enum ArithOp {` | addition | Added: ArithOp + Term arithmetic constructors (new A7) |
| 89 | `+    pub fn arith(op: ArithOp, args: impl IntoIterator<Item = Term>) -> Self {` | addition | Added: ArithOp + Term arithmetic constructors (new A7) |
| 90 | `+    pub fn add(l: Term, r: Term) -> Self {` | addition | Added: ArithOp + Term arithmetic constructors (new A7) |
| 91 | `+    pub fn sub(l: Term, r: Term) -> Self {` | addition | Added: ArithOp + Term arithmetic constructors (new A7) |
| 92 | `+    pub fn mul(l: Term, r: Term) -> Self {` | addition | Added: ArithOp + Term arithmetic constructors (new A7) |
| 93 | `+    pub fn neg(t: Term) -> Self {` | addition | Added: ArithOp + Term arithmetic constructors (new A7) |
| 94 | `+pub struct Parameter {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 95 | `+    pub name: String,` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 96 | `+    pub sort: Sort,` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 97 | `+pub struct SymbolDeclaration {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 98 | `+    pub name: String,` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 99 | `+    pub parameters: Vec<Parameter>,` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 100 | `+    pub result: Sort,` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 101 | `+    pub body: Option<Term>,` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 102 | `+    pub fn constant(name: impl Into<String>, sort: Sort) -> Self {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 103 | `+    pub fn constant_defined(name: impl Into<String>, sort: Sort, body: Term) -> Self {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 104 | `+    pub fn function(name: impl Into<String>, parameters: Vec<Parameter>, result: Sort) -> Self {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 105 | `+    pub fn function_defined(` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 106 | `+    pub fn arity(&self) -> usize {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 107 | `+pub enum Declaration {` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 108 | `+    pub fn variable(name: impl Into<String>, sort: Sort) -> Self {` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 109 | `+    pub fn name(&self) -> &str {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 110 | `+pub enum ObligationError {` | breaking | Added: ObligationError enum (new A9) |
| 111 | `-    pub fn with_decl(mut self, name: impl Into<String>, sort: Sort) -> Self {` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 112 | `+    pub fn with_variable(mut self, name: impl Into<String>, sort: Sort) -> Self {` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 113 | `+    pub fn with_decl(mut self, declaration: Declaration) -> Self {` | breaking | Changed: Declaration enum / with_decl changed (new C5) |
| 114 | `+    pub fn with_symbol(self, declaration: SymbolDeclaration) -> Self {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 115 | `+    pub fn variables(&self) -> impl Iterator<Item = &Declaration> {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 116 | `+    pub fn symbols(&self) -> impl Iterator<Item = &SymbolDeclaration> {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 117 | `+    pub fn definitions_in_order(&self) -> Result<Vec<&SymbolDeclaration>, ObligationError> {` | addition | Existing Changed (U12): Obligation::definitions_in_order added |
| 118 | `+    pub fn validate(&self) -> Result<(), ObligationError> {` | addition | Added: Parameter/SymbolDeclaration/Declaration::name/Obligation::{with_symbol,variables,symbols,validate} (new A8) |
| 119 | `+    pub fn digest(&self) -> Result<String, ObligationError> {` | addition | Existing Changed (U10): Obligation::digest() new and validating |
| 120 | `+    pub fn canonical(&self) -> String {` | breaking | Changed: digest migrates to SHA-256 over canonical v2 (new C11) |
| 121 | `+    pub fn left_annihilator(` | addition | Added: annihilator obligation constructors (new A10) |
| 122 | `+    pub fn left_annihilator_in(` | addition | Added: annihilator obligation constructors (new A10) |
| 123 | `+    pub fn right_annihilator(` | addition | Added: annihilator obligation constructors (new A10) |
| 124 | `+    pub fn right_annihilator_in(` | addition | Added: annihilator obligation constructors (new A10) |
| 125 | `+    pub fn witness_ref(&self) -> String {` | addition | Added: ProofEvidence::{witness_ref,certificate_notes} public (new A11) |
| 126 | `+    pub fn certificate_notes(&self) -> String {` | addition | Added: ProofEvidence::{witness_ref,certificate_notes} public (new A11) |
| 127 | `-    pub fn certificate<B: VerificationBackend>(` | breaking | Existing Fixed (U9): trust boundary and proof bridge; matches_obligation, assume_checked |
| 128 | `+    pub fn certificate(` | breaking | Existing Changed (U10): Certificate::from_obligation and ProofBridge::certificate return Result |
| 129 | `+pub struct BackendFailure {` | addition | Existing Changed (U14): summaries distinguish executed/unrun/failed; BackendFailure added |
| 130 | `+    pub backend: &'static str,` | addition | Existing Changed (U14): summaries distinguish executed/unrun/failed; BackendFailure added |
| 131 | `+    pub obligation_id: Option<usize>,` | addition | Existing Changed (U14): summaries distinguish executed/unrun/failed; BackendFailure added |
| 132 | `+    pub name: String,` | addition | Existing Changed (U14): summaries distinguish executed/unrun/failed; BackendFailure added |
| 133 | `+    pub obligation_id: usize,` | breaking | Changed: ObligationReport gains obligation_id/obligation (new C12) |
| 134 | `+    pub obligation: Obligation,` | breaking | Changed: ObligationReport gains obligation_id/obligation (new C12) |
| 135 | `-    pub fn succeeded(&self) -> bool {` | breaking | Changed: ObligationReport::succeeded trusted binding; unrun added (new C13) |
| 136 | `+    pub fn unrun(&self) -> bool {` | addition | Changed: ObligationReport::succeeded trusted binding; unrun added (new C13) |
| 137 | `+    pub fn succeeded(&self) -> bool {` | breaking | Changed: ObligationReport::succeeded trusted binding; unrun added (new C13) |
| 138 | `+    pub fn to_json(&self) -> String {` | addition | Added: ObligationReport::{to_json,to_markdown} (new A12) |
| 139 | `+    pub fn to_markdown(&self) -> String {` | addition | Added: ObligationReport::{to_json,to_markdown} (new A12) |
| 140 | `+    pub fn executed_count(&self) -> usize {` | addition | Existing Changed (U14): summaries distinguish executed/unrun/failed; BackendFailure added |
| 141 | `+    pub fn unrun_count(&self) -> usize {` | addition | Existing Changed (U14): summaries distinguish executed/unrun/failed; BackendFailure added |
| 142 | `+    pub fn failed_backend_details(&self) -> Vec<BackendFailure> {` | addition | Existing Changed (U14): summaries distinguish executed/unrun/failed; BackendFailure added |
| 143 | `+    pub fn failed_backends(&self) -> Vec<String> {` | addition | Existing Changed (U14): summaries distinguish executed/unrun/failed; BackendFailure added |
| 144 | `+pub const OUTPUT_CAP: usize = 4 * 1024 * 1024;` | addition | Existing Changed (U14): ExecutionResult::output_truncated + OUTPUT_CAP |
| 145 | `+    pub statuses: Vec<ExecutionStatus>,` | breaking | Changed: SmtOutput gains statuses/error_lines (new C14) |
| 146 | `+    pub error_lines: Vec<String>,` | breaking | Changed: SmtOutput gains statuses/error_lines (new C14) |
| 147 | `+    pub non_response_lines: Vec<String>,` | breaking | Existing Changed (U11): SmtOutput gains non_response_lines / LeanOutput gains malformed_lines |
| 148 | `+pub enum SmtVerdict {` | addition | Added: SmtVerdict + SmtOutput::verdict (new A13) |
| 149 | `+    pub fn verdict(&self) -> SmtVerdict {` | addition | Added: SmtVerdict + SmtOutput::verdict (new A13) |
| 150 | `+    pub sorry_count: usize,` | breaking | Changed: LeanOutput gains sorry_count (new C15) |
| 151 | `+    pub malformed_lines: Vec<String>,` | breaking | Existing Changed (U11): SmtOutput gains non_response_lines / LeanOutput gains malformed_lines |
| 152 | `+    pub artifact_digest_at_execution: Option<String>,` | breaking | Changed: ExecutionResult gains artifact_digest_at_execution (new C16) |
| 153 | `+    pub output_truncated: bool,` | breaking | Existing Changed (U14): ExecutionResult::output_truncated + OUTPUT_CAP |
| 154 | `-    pub fn certificate_for_obligation(&self, obligation: &str) -> Option<Certificate> {` | breaking | Existing Fixed (U5b): trust and identity hardening; certificate_for, with_deadline |
| 155 | `+    pub fn is_trusted_success(&self) -> bool {` | addition | Existing Fixed (U5b): trust and identity hardening; certificate_for, with_deadline |
| 156 | `+    pub fn belongs_to(&self, plan: &InvocationPlan) -> bool {` | addition | Existing Fixed (U5b): trust and identity hardening; certificate_for, with_deadline |
| 157 | `+    pub fn certificate_for(` | breaking | Existing Fixed (U5b): trust and identity hardening; certificate_for, with_deadline |
| 158 | `-pub struct LocalProcessRunner;` | breaking | Changed: LocalProcessRunner no longer unit; new/with_deadline (new C17) |
| 159 | `+pub struct LocalProcessRunner {` | breaking | Changed: LocalProcessRunner no longer unit; new/with_deadline (new C17) |
| 160 | `+    pub fn new() -> Self {` | addition | Changed: LocalProcessRunner no longer unit; new/with_deadline (new C17) |
| 161 | `+    pub fn with_deadline(mut self, per_process: core::time::Duration) -> Self {` | addition | Changed: LocalProcessRunner no longer unit; new/with_deadline (new C17) |
| 162 | `-pub fn parse_smt_output(stdout: &str) -> SmtOutput {` | breaking | Changed: parse_smt_output takes stderr (new C18) |
| 163 | `+pub fn parse_smt_output(stdout: &str, stderr: &str) -> SmtOutput {` | breaking | Changed: parse_smt_output takes stderr (new C18) |
| 164 | `-    pub fn dry_run_report(&self) -> VerificationReport {` | breaking | Changed: VerificationSession::dry_run_report returns io::Result (new C19) |
| 165 | `+    pub fn dry_run_report(&self) -> io::Result<VerificationReport> {` | breaking | Changed: VerificationSession::dry_run_report returns io::Result (new C19) |
| 166 | `-    pub fn require_binary(&self, role: &str) -> &str {` | breaking | Changed: require_* replaced by try_* + SignatureError (new C20) |
| 167 | `+    pub fn try_binary(&self, role: &str) -> Result<&str, SignatureError> {` | breaking | Changed: require_* replaced by try_* + SignatureError (new C20) |
| 168 | `-    pub fn require_unary(&self, role: &str) -> &str {` | breaking | Changed: require_* replaced by try_* + SignatureError (new C20) |
| 169 | `+    pub fn try_unary(&self, role: &str) -> Result<&str, SignatureError> {` | breaking | Changed: require_* replaced by try_* + SignatureError (new C20) |
| 170 | `-    pub fn require_constant(&self, role: &str) -> &str {` | breaking | Changed: require_* replaced by try_* + SignatureError (new C20) |
| 171 | `+    pub fn try_constant(&self, role: &str) -> Result<&str, SignatureError> {` | breaking | Changed: require_* replaced by try_* + SignatureError (new C20) |
| 172 | `+pub enum SignatureError {` | breaking | Changed: require_* replaced by try_* + SignatureError (new C20) |
| 173 | `-    pub fn export(obligation: &Obligation) -> String {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 174 | `+    pub fn export(obligation: &Obligation) -> Result<String, ObligationError> {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 175 | `-    pub fn export_bundle(bundle: &ObligationBundle) -> Vec<(String, String)> {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 176 | `+    pub fn export_bundle(` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 177 | `-pub fn export_obligation(obligation: &Obligation) -> String {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 178 | `+pub fn export_obligation(obligation: &Obligation) -> Result<String, ObligationError> {` | breaking | Existing Changed (U12): SMT/Lean/Kani exporters return Result<_, ObligationError> |
| 179 | `+pub enum TrustError {` | breaking | Existing Changed (U10): TrustError is an enum |
| 180 | `+    pub fn matches_obligation(&self, obligation: &Obligation) -> Result<(), TrustError> {` | addition | Existing Fixed (U9): trust boundary and proof bridge; matches_obligation, assume_checked |
| 181 | `+    pub unsafe fn assume_checked(` | addition | Existing Fixed (U9): trust boundary and proof bridge; matches_obligation, assume_checked |

## R4 #34 minimum groups whose defining lines are not `^[+-]\s*pub ` (not in `api`)

These are also covered by the U23 bullets so the R4 minimum list is complete beyond the `pub`-line regex.

| R4 group | covering CHANGELOG bullet |
|---|---|
| `Term::Arith` exhaustive matches | Changed: `Term::Arith { op: ArithOp, args }` is a new variant (new C6) |
| fallible law `_in` methods (`_in` return type changed Self → Result<Self, ObligationError>, and `Signature::require_*` → `try_*`) | Changed: the signature-driven law `_in` methods return Result (new C8); Changed: `AlgebraicSignature::require_*` replaced by `try_*` (new C20) |
| six changed bundle constructors | Changed: six bundle constructors explicit signature (new C3) |
| identity/inverse row names | Changed: bundle law row names changed (new C9) |
| law labels and counts | Changed: law property labels and bundle counts changed (new C10) |
| GPU carriers | Changed: GPU carriers are Int variables with declared predicate symbols (new C7) |
| v2 canonical digest migration | Changed: digest migrates to SHA-256 over canonical v2 (new C11) |
| artifact writer/dry-run return type lines (the `pub fn` lines are unchanged; return lines changed) | Changed: artifact writers return Result<ArtifactBatch, ArtifactError> (new C1) |
| session `dry_run_report` | Changed: VerificationSession::dry_run_report returns io::Result (new C19) [api 164–165] |
| extra `parse_smt_output` parameter | Changed: parse_smt_output takes stderr (new C18) [api 162–163] |
| unit `LocalProcessRunner` removal | Changed: LocalProcessRunner no longer unit; new/with_deadline (new C17) [api 158–159] |
| `ArtifactRecord.{id,kind}` literal break | Changed: ArtifactRecord gains id/kind (new C2) [api 3–4] |
| `ObligationReport.{obligation_id,obligation}` literal break | Changed: ObligationReport gains obligation_id/obligation (new C12) [api 133–134] |
| `InvocationPlan.obligation_id` literal break | Changed: InvocationPlan gains obligation_id/statement_digest/artifact_digest (new C4) [api 26] |
| `ExecutionResult.artifact_digest_at_execution` literal break | Changed: ExecutionResult gains artifact_digest_at_execution (new C16) [api 152] |
| `SmtOutput`'s status/error fields literal break | Changed: SmtOutput gains statuses/error_lines (new C14) [api 145–146] |

## Non-breaking classifications (summary)

- **not-a-change (`api` 70, 71, 73, 74, 75, 76)**: re-export list lines only (`lib.rs`); the newly re-exported items are documented in new A1–A13 / existing bullets at their definitions.
- **addition**: new public items (modules, enums, structs, methods, builders, property markers) — mapped individually in the table above. No existing signature was changed by these lines.
