#!/usr/bin/env python3
"""Build the cumulative U23/U31 API map from the retained extraction oracle.

Reads api-records.json (the exact 295-line raw / 276-line production / 19-line
fixture extraction of 2453b82..4312216) and writes the markdown map relative
to this script. No git command is run here.
"""
from pathlib import Path
import json, sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
RECORDS = HERE / "api-records.json"
MAP = REPO / "docs/plans/audit-0.10-karpal-verify-u23-map.md"
CHANGELOG = REPO / "CHANGELOG.md"

K = {
 "A1": "`ArtifactKind` (`Smt`, `Lean`, `Kani`) and `ArtifactBatch::{record, plan}` added",
 "A2": "`ObligationBundle::validate` added",
 "A3": "`InvocationPlan::with_obligation_id` added",
 "A4": "`hash` module and `hash::sha256_hex` added",
 "A5": "`json` module (`escape_string`, `string`)",
 "A6": "law marker structs",
 "A7": "`ArithOp` (`Add`, `Sub`, `Mul`, `Neg`)",
 "A8": "declaration/symbol API added",
 "A9": "`ObligationError` enum added",
 "A10": "`Obligation::{left_annihilator, left_annihilator_in, right_annihilator, right_annihilator_in}` added",
 "A11": "`ProofEvidence::{witness_ref, certificate_notes}` made public",
 "A12": "`ObligationReport::{to_json, to_markdown}` added",
 "A13": "`SmtVerdict` (`Sat`, `Unsat`, `Unknown`, `Untrusted(String)`)",
 "C1": "artifact writers return `Result<ArtifactBatch, ArtifactError>`",
 "C2": "`ArtifactRecord` gains `id: Option<usize>`",
 "C3": "six bundle constructors take explicit carrier",
 "C4": "`InvocationPlan` gains `obligation_id",
 "C5": "`Declaration` is now an enum",
 "C6": "`Term::Arith { op: ArithOp, args }` is a new variant",
 "C7": "GPU obligation carriers are `Int` variables",
 "C8": "signature-driven law `_in` methods return `Result<Self, ObligationError>`",
 "C9": "bundle law row names changed",
 "C10": "law property labels and bundle counts changed",
 "C11": "obligation digest migrates to SHA-256",
 "C12": "`ObligationReport` gains `obligation_id: usize`",
 "C13": "`ObligationReport::succeeded()` requires a trusted SMT success",
 "C14": "`SmtOutput` gains `statuses: Vec<ExecutionStatus>`",
 "C15": "`LeanOutput` gains `sorry_count: usize`",
 "C16": "`ExecutionResult` gains `artifact_digest_at_execution",
 "C17": "`LocalProcessRunner` is no longer a unit struct",
 "C18": "`parse_smt_output` takes a second `stderr` parameter",
 "C19": "`VerificationSession::dry_run_report` returns `io::Result<VerificationReport>`",
 "C20": "`AlgebraicSignature::require_*` is replaced by fallible `try_*`",
 "U9": "trust boundary and proof bridge hardened (U9)",
 "U5B": "trust and identity hardening (U5b)",
 "U10_DIGEST": "`Obligation::digest()` is new and validating (U10)",
 "U10_CERT": "`Certificate::from_obligation` and `ProofBridge::certificate` return `Result`",
 "U11_DECODE": "`json::decode_json_string_value` added (U11)",
 "U11_OUT": "`SmtOutput` gains `non_response_lines` and `LeanOutput` gains `malformed_lines`",
 "U12": "SMT, Lean and Kani exporters return `Result<_, ObligationError>`",
 "U12_DEFS": "`Obligation::definitions_in_order` returns a symbol's defined bodies",
 "U14_INV": "`InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>` (U14)",
 "U14_LAYOUT": "`ArtifactLayout::validate` and `ArtifactError::{NonUtf8Dir, Invocation}` are new (U14)",
 "U14_SUMMARY": "summaries distinguish executed, unrun and failed (U14)",
 "U14_TRUNC": "`ExecutionResult::output_truncated` is new (U14)",
 "U16_SLOT": "`SlotCheck` and `check_slot`/`module_check` are new (U16)",
 "U16_CHECKS": "`ObligationReport::{smt_check, kani_check, lean_check}`",
 "U16_REASON": "`BackendFailure::reason` is new",
 "U16_ROUTE": "one slot check routes every row result (U16)",
 "U16_MODULE": "Lean module is certified independently of the rows (U16)",
 "U16_SUCCESS": "`VerificationReport::is_success` requires at least one execution (U16)",
 "U17_TRUNC": "a truncated transcript is never trusted (U17)",
 "U17_REASON": "SMT `(:reason-unknown …)` block holds exactly one allowed value (U17)",
 "U17_JSON": "Lean JSON diagnostic lines must be complete top-level records (U17)",
 "U17_CACHE": "stored parse cache that contradicts the transcript",
 "U17_DIAG": "report diagnostics are regenerated from the current transcript",
 "TERM_DROP": "`Term` implements `Drop`",
 "U24": "`ExecutionResult` construction is sealed behind receipt/authority fields",
 "U25": "`ModuleReport` and `VerificationReport` are struct-literal breaks",
 "U26": "checking-invocation grammar, owned project staging and layout containment",
 "U27": "strict bounded JSON/Lean/SMT transcript grammars and module-aware attribution",
 "U28": "Lean identifiers are quoted, non-lossy and strictly validated",
 "U29": "SMT collision preflight, Kani typed refusals/assumptions/grouping",
 "U30": "direct `_in` constructors validate immediately",
 "TRACTS": "trait derives: `Sort` gains `PartialOrd` and `Ord`",
 "ERRORS": "error payloads and conversions",
}

def bullet_lines():
    s = CHANGELOG.read_text().splitlines()
    in_u = False
    out = []
    for line in s:
        if line.startswith("## [Unreleased]"):
            in_u = True; continue
        if in_u and line.startswith("## ["):
            break
        if in_u and line.startswith("- "):
            out.append(line)
    return out

def check_keys():
    bs = bullet_lines()
    for k, needle in K.items():
        hits = [b for b in bs if needle in b]
        if len(hits) != 1:
            raise SystemExit(f"key {k}: {needle!r} hits {len(hits)}")

# aligned to records['raw'] order (295 rows)
# each entry: (kind, destination-key or explicit not-a-change reason)
RAW = [
 ("breaking","C1"), #1
 ("addition","A1"), #2
 ("breaking","C2"), #3
 ("breaking","C2"), #4
 ("addition","A1"), #5
 ("addition","A1"), #6
 ("addition","U14_LAYOUT"), #7 artifact validate
 ("addition","A2"), #8
 ("breaking","C3"), #9
 ("addition","C3"), #10
 ("breaking","C3"), #11
 ("addition","C3"), #12
 ("breaking","C3"), #13
 ("breaking","C3"), #14
 ("breaking","C3"), #15
 ("addition","C3"), #16
 ("breaking","C3"), #17
 ("addition","C3"), #18
 ("breaking","C3"), #19
 ("breaking","C3"), #20
 ("addition","C3"), #21
 ("breaking","C3"), #22
 ("breaking","C3"), #23
 ("addition","C3"), #24
 ("breaking","U14_INV"), #25 InvocationError
 ("addition","U15_PLACEHOLDER"), #26 replace later -> U15? no key! add U15 key
 ("addition","U15_PLACEHOLDER"), #27
 ("addition","U15_PLACEHOLDER"), #28
 ("addition","U15_PLACEHOLDER"), #29
 ("addition","U15_PLACEHOLDER"), #30
 ("addition","U26"), #31 driver accessor
 ("addition","U26"), #32 selector
 ("addition","U15_PLACEHOLDER"), #33 module accessor
 ("breaking","C4"), #34
 ("breaking","U15_PLACEHOLDER"), #35 binding field
 ("addition","A3"), #36
 ("breaking","U14_INV"), #37
 ("breaking","U14_INV"), #38
 ("breaking","U14_INV"), #39
 ("breaking","U14_INV"), #40
 ("breaking","U14_INV"), #41
 ("addition","U26"), #42 lean_in_project
 ("breaking","U14_INV"), #43
 ("breaking","U12"), #44
 ("breaking","U12"), #45
 ("breaking","U12"), #46
 ("breaking","U12"), #47
 ("breaking","U12"), #48
 ("breaking","U12"), #49
 ("breaking","U12"), #50
 ("breaking","U12"), #51
 ("addition","A4"), #52
 ("addition","A5"), #53
 ("addition","A5"), #54
 ("addition","U27"), #55
 ("addition","U27"), #56
 ("addition","U27"), #57
 ("addition","U27"), #58
 ("addition","U27"), #59
 ("addition","U27"), #60
 ("addition","U27"), #61
 ("addition","U27"), #62
 ("addition","U27"), #63
 ("addition","U27"), #64
 ("addition","U27"), #65
 ("addition","U17_JSON"), #66 decode_quoted_string
 ("addition","U11_DECODE"), #67
 ("addition","U17_JSON"), #68
 ("addition","U27"), #69
 ("breaking","U12"), #70
 ("breaking","U12"), #71
 ("breaking","U12"), #72
 ("breaking","U12"), #73
 ("breaking","U28"), #74
 ("breaking","U28"), #75
 ("breaking","U12"), #76
 ("breaking","U12"), #77
 ("breaking","U12"), #78
 ("breaking","U12"), #79
 ("breaking","U12"), #80
 ("breaking","U12"), #81
 ("breaking","U12"), #82
 ("breaking","U12"), #83
 ("breaking","U12"), #84
 ("breaking","U12"), #85
 ("breaking","U12"), #86
 ("breaking","U12"), #87
 ("addition","A4"), #88
 ("addition","A5"), #89
 ("not-a-change","not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table"), #90
 ("not-a-change","not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table"), #91
 ("addition","A5"), #92
 ("not-a-change","not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table"), #93
 ("not-a-change","not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table"), #94
 ("not-a-change","not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table"), #95
 ("not-a-change","not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table"), #96
 ("addition","A6"), #97
 ("addition","A6"), #98
 ("addition","A6"), #99
 ("addition","A6"), #100
 ("addition","A6"), #101
 ("addition","A6"), #102
 ("addition","A6"), #103
 ("breaking","C5"), #104
 ("breaking","C5"), #105
 ("breaking","C5"), #106
 ("breaking","C5"), #107
 ("addition","A7"), #108
 ("addition","A7"), #109
 ("addition","A7"), #110
 ("addition","A7"), #111
 ("addition","A7"), #112
 ("addition","A7"), #113
 ("addition","A8"), #114
 ("addition","A8"), #115
 ("addition","A8"), #116
 ("addition","A8"), #117
 ("addition","A8"), #118
 ("addition","A8"), #119
 ("addition","A8"), #120
 ("addition","A8"), #121
 ("addition","A8"), #122
 ("addition","A8"), #123
 ("addition","A8"), #124
 ("addition","A8"), #125
 ("addition","A8"), #126
 ("breaking","C5"), #127
 ("breaking","C5"), #128
 ("addition","A8"), #129
 ("addition","A9"), #130
 ("breaking","C5"), #131
 ("breaking","C5"), #132
 ("breaking","C5"), #133
 ("addition","A8"), #134
 ("addition","A8"), #135
 ("addition","A8"), #136
 ("addition","U12_DEFS"), #137
 ("addition","A8"), #138
 ("addition","U10_DIGEST"), #139
 ("breaking","C11"), #140
 ("addition","A10"), #141
 ("addition","A10"), #142
 ("addition","A10"), #143
 ("addition","A10"), #144
 ("addition","A11"), #145
 ("addition","A11"), #146
 ("breaking","U10_CERT"), #147
 ("breaking","U10_CERT"), #148
 ("addition","U14_SUMMARY"), #149
 ("addition","U14_SUMMARY"), #150
 ("addition","U14_SUMMARY"), #151
 ("addition","U14_SUMMARY"), #152
 ("addition","U16_REASON"), #153
 ("addition","U16_SLOT"), #154
 ("addition","U25"), #155
 ("addition","U25"), #156
 ("addition","U16_SLOT"), #157
 ("addition","U16_SLOT"), #158
 ("breaking","C12"), #159
 ("breaking","C12"), #160
 ("addition","C13"), #161
 ("addition","U16_CHECKS"), #162
 ("addition","U16_CHECKS"), #163
 ("addition","U25"), #164 lean_check detached semantics
 ("addition","U24"), #165 succeeded_for
 ("addition","A12"), #166
 ("addition","A12"), #167
 ("breaking","U25"), #168
 ("breaking","U25"), #169
 ("breaking","U25"), #170
 ("breaking","U25"), #171
 ("breaking","U25"), #172
 ("breaking","U25"), #173
 ("breaking","U25"), #174
 ("breaking","U25"), #175
 ("breaking","U25"), #176
 ("not-a-change","not-a-change: VerificationReport::obligation_count unchanged by the U25 report rewrite"), #177
 ("breaking","U25"), #178 success_count semantics
 ("breaking","U25"), #179 failure_count semantics
 ("breaking","U25"), #180 is_success semantics
 ("breaking","U25"), #181 to_json schema
 ("breaking","U25"), #182 to_markdown schema
 ("not-a-change","not-a-change: dry_run_report signature unchanged by the U25 report rewrite"), #183
 ("breaking","U25"), #184
 ("breaking","U25"), #185
 ("breaking","U25"), #186
 ("breaking","U25"), #187
 ("breaking","U25"), #188
 ("breaking","U25"), #189
 ("not-a-change","not-a-change: VerificationReport::obligation_count unchanged by the U25 report rewrite"), #190
 ("addition","U25"), #191 lean_check_for
 ("addition","U25"), #192 executed_count
 ("breaking","U25"), #193 success_count
 ("breaking","U25"), #194 failure_count
 ("addition","U25"), #195 unrun_count
 ("addition","U25"), #196 failed_backend_details
 ("addition","U14_SUMMARY"), #197 failed_backends
 ("addition","U16_SLOT"), #198 module_check
 ("breaking","U25"), #199 is_success
 ("breaking","U25"), #200 to_json
 ("breaking","U25"), #201 to_markdown
 ("not-a-change","not-a-change: dry_run_report signature unchanged by the U25 report rewrite"), #202
 ("addition","U14_TRUNC"), #203 OUTPUT_CAP
 ("addition","U17_REASON"), #204
 ("breaking","C14"), #205
 ("breaking","C14"), #206
 ("breaking","U11_OUT"), #207
 ("addition","A13"), #208
 ("addition","A13"), #209
 ("breaking","U27"), #210 standalone_theorem_hits
 ("breaking","C15"), #211
 ("breaking","U11_OUT"), #212
 ("addition","U24"), #213
 ("addition","U24"), #214
 ("addition","U24"), #215
 ("addition","U24"), #216
 ("addition","U24"), #217
 ("addition","U24"), #218
 ("addition","U24"), #219
 ("addition","U24"), #220
 ("addition","U24"), #221
 ("addition","U24"), #222
 ("addition","U24"), #223
 ("addition","U24"), #224
 ("breaking","C16"), #225
 ("breaking","U14_TRUNC"), #226
 ("addition","U24"), #227
 ("addition","U24"), #228
 ("addition","U24"), #229
 ("addition","U24"), #230
 ("addition","U24"), #231
 ("addition","U24"), #232
 ("addition","U24"), #233
 ("breaking","U5B"), #234
 ("breaking","U24"), #235 is_trusted_success observed mismatch
 ("addition","U17_CACHE"), #236
 ("addition","U17_CACHE"), #237
 ("addition","U5B"), #238
 ("breaking","U24"), #239 certificate_for
 ("breaking","C17"), #240
 ("breaking","C17"), #241
 ("addition","C17"), #242
 ("addition","C17"), #243
 ("breaking","C18"), #244
 ("not-a-change","not-a-change: parse_smt_status signature unchanged; moved by the parse_smt_output hunk"), #245
 ("breaking","U27"), #246 error_count malformed/transcript behavior
 ("breaking","U27"), #247 legacy attribution behavior changed
 ("breaking","U27"), #248 legacy attribution behavior changed
 ("breaking","U27"), #249 parse_lean_output strict grammar behavior
 ("breaking","C18"), #250
 ("not-a-change","not-a-change: parse_smt_status signature unchanged; moved by the parse_smt_output hunk"), #251
 ("breaking","U17_JSON"), #252 error_count
 ("addition","U17_JSON"), #253 malformed_count
 ("breaking","U27"), #254 legacy attribution behavior changed
 ("addition","U27"), #255
 ("breaking","U27"), #256 legacy attribution behavior changed
 ("addition","U27"), #257
 ("breaking","U27"), #258
 ("breaking","C19"), #259
 ("breaking","C19"), #260
 ("breaking","C20"), #261
 ("breaking","C20"), #262
 ("breaking","C20"), #263
 ("breaking","C20"), #264
 ("breaking","C20"), #265
 ("breaking","C20"), #266
 ("breaking","C20"), #267
 ("breaking","U12"), #268
 ("breaking","U12"), #269
 ("breaking","U12"), #270
 ("breaking","U12"), #271
 ("breaking","U12"), #272
 ("breaking","U12"), #273
 ("breaking","U24"), #274 TrustError enum
 ("addition","U9"), #275
 ("addition","U9"), #276
]

# Add U15 PlanBinding key used above
K["U15_PLACEHOLDER"] = "export-derived `PlanBinding` replaces caller-settable plan digests"

INVENTORY = [
 ("NR01","Term::Arith exhaustive matches","obligation.rs::Term", "breaking","C6"),
 ("NR02","fallible law `_in` methods","obligation.rs direct `_in` constructors", "breaking","C8"),
 ("NR03","Signature require_* -> try_*","signature.rs require_*/try_*", "breaking","C20"),
 ("NR04","six changed bundle constructors","bundle.rs constructors", "breaking","C3"),
 ("NR05","identity/inverse row names","bundle.rs law rows", "breaking","C9"),
 ("NR06","law labels and counts","obligation.rs property labels / bundle.rs counts", "breaking","C10"),
 ("NR07","GPU carriers","gpu.rs builders", "breaking","C7"),
 ("NR08","v2 canonical digest migration","obligation.rs digest/canonical", "breaking","C11"),
 ("NR09","artifact writer/dry-run return-type lines (pub fn lines unchanged)","artifact.rs writers", "breaking","C1"),
 ("NR10","session dry_run_report return","session.rs::VerificationSession::dry_run_report", "breaking","C19"),
 ("NR11","extra parse_smt_output parameter","runner.rs::parse_smt_output", "breaking","C18"),
 ("NR12","unit LocalProcessRunner removal","runner.rs::LocalProcessRunner", "breaking","C17"),
 ("NR13","ArtifactRecord literal break","artifact.rs::ArtifactRecord", "breaking","C2"),
 ("NR14","ObligationReport literal break","report.rs::ObligationReport", "breaking","C12"),
 ("NR15","InvocationPlan obligation_id literal break","command.rs::InvocationPlan", "breaking","C4"),
 ("NR16","ExecutionResult artifact_digest_at_execution literal break","runner.rs::ExecutionResult", "breaking","C16"),
 ("NR17","SmtOutput status/error fields literal break","runner.rs::SmtOutput", "breaking","C14"),
 ("NR18","`*_with_prelude` multiline signatures (pub fn line unchanged, return changed to Result)","export.rs / lean.rs *_with_prelude", "breaking","U12"),
 ("NR19","`Certificate::from_obligation` multiline signature return changed to Result","trust.rs::Certificate::from_obligation", "breaking","U10_CERT"),
 ("NR20","`impl Hash for Term`","obligation.rs::impl Hash for Term", "addition","U19_HASH"),
 ("NR21","`impl Drop for Term`","obligation.rs::impl Drop for Term", "breaking","TERM_DROP"),
 ("NR22","iterative `Clone`/`Debug`/`PartialEq`/`Eq` for Term","obligation.rs Term trait impls", "breaking","U19_HASH"),
 ("NR23","actual root export: `ArtifactKind`","lib.rs artifact re-exports (ArtifactRecord was already exported at base)", "addition","A1"),
 ("NR24","actual root export: command `InvocationError`/`PlanBinding`","lib.rs command re-exports", "breaking","U26"),
 ("NR25","actual root export: `Declaration`","lib.rs declaration re-export", "breaking","C5"),
 ("NR26","law-marker root-export correction: root exports HasIdentity, LeftDistributes, RightDistributes, LeftAnnihilates, RightAnnihilates; HasLeftIdentity/HasRightIdentity module-only","lib.rs obligation re-export list", "breaking","A6"),
 ("NR27","actual root export: `ExecutionAuthority`","lib.rs runner re-exports", "addition","U24"),
 ("NR28","actual root export: `report::RowOutcome` is module-only (not root re-exported)","lib.rs report re-exports", "addition","U25"),
 ("NR29","actual root export: `json` items are module-only except `escape_json_string` alias","lib.rs json/module exports", "addition","A5"),
 ("NR30","actual root export: `OUTPUT_CAP`","lib.rs runner re-exports", "addition","U14_TRUNC"),
 ("NR31","`ExecutionRejection` is `pub(crate)` and `ObservedExecution` private (not exported API; visible via rejection_reason / TrustError::Rejected)","runner.rs private receipt/rejection", "breaking","U24"),
 ("NR32","`CheckingInvocation` is an `ExecutionAuthority` variant","runner.rs::ExecutionAuthority::CheckingInvocation", "addition","U24"),
 ("NR33","`PlanBinding` / `InvocationPlan.binding` accessor and field","command.rs::PlanBinding and InvocationPlan", "breaking","U15_PLACEHOLDER"),
 ("NR34","`InvocationError::{NonUtf8Path, UnsupportedDriver, UnsupportedArguments}` variants","command.rs::InvocationError", "breaking","U26"),
 ("NR35","`ArtifactError::{NonUtf8Path, InvalidLayout}` variants","artifact.rs::ArtifactError", "breaking","U26"),
 ("NR36","`TrustError::{Unbound, Rejected, Unobserved, ExecutionChanged, NotChecking}` variants and Display","trust.rs::TrustError", "breaking","U24"),
 ("NR37","JSON error/work types and variants","json.rs::{JsonRecordError, JsonObjectWork, JsonWorkReport, JSON_MAX_DEPTH}", "addition","U27"),
 ("NR38","`LeanOutput::standalone_theorem_hits`","runner.rs::LeanOutput", "breaking","U27"),
 ("NR39","module-aware Lean output methods","runner.rs::{theorem_diagnostics_in_module, has_theorem_failure_in_module}", "addition","U27"),
 ("NR40","report refusal fields","report.rs::{ModuleReport.module_failure/export_failure/source_digest, VerificationReport.additional_failures}", "breaking","U25"),
 ("NR41","`InvalidLayout`, `UnsupportedArguments`, role grammar, `lean_in_project`, binding accessors, owned project staging and deadline behavior","artifact.rs / command.rs / runner.rs (U26)", "breaking","U26"),
 ("NR42","Lean alias/identifier/Int/Bool/Real/Named behavior","lean.rs / export.rs (U28)", "breaking","U28"),
 ("NR43","SMT collision, Kani opaque/identifier/grouping/assumptions, per-row artifact skip","smt.rs / kani.rs / artifact.rs (U29)", "breaking","U29"),
 ("NR44","immediate `_in` validation, changed error precedence, test-only strict child traversal","obligation.rs / tests/common/mod.rs (U30)", "breaking","U30"),
 ("NR45","`Term` Drop source-break migration (owned field move E0509)","obligation.rs::impl Drop for Term; fixtures term_move.rs / term_borrowed.rs", "breaking","TERM_DROP"),
 ("NR46","actual root export: `SmtVerdict`","lib.rs runner re-exports", "addition","A13"),
 ("NR47","actual root export: `BackendFailure`","lib.rs report re-exports", "addition","U14_SUMMARY"),
 ("NR48","actual root export: `SlotCheck`, `check_slot`, `module_check`","lib.rs report re-exports", "addition","U16_SLOT"),
 ("NR49","actual root export: `SignatureError`","lib.rs signature re-exports", "breaking","C20"),
 ("NR50","actual root export: `TrustError`","lib.rs trust re-exports", "breaking","U24"),
 ("NR51","actual root export: `ArtifactError`","lib.rs artifact re-exports", "breaking","C1"),
 ("NR52","actual root export: `Parameter`, `SymbolDeclaration`","lib.rs obligation re-exports", "addition","A8"),
 ("NR53","actual root export: `ArithOp`","lib.rs obligation re-exports", "addition","A7"),
 ("NR54","actual root export: `ObligationError`","lib.rs obligation re-exports", "addition","A9"),
 ("NR55","actual root export: `ModuleReport`, `VerificationReport`, `execute_report`, `dry_run_report`","lib.rs report re-exports", "breaking","U25"),
 ("NR56","actual root export: `Lean4`, `LeanExport`, `LeanPrelude`, `LeanTheorem`, `export_with_prelude`","lib.rs lean re-exports", "breaking","U12"),
 ("NR57","actual root export: `ExecutionResultFields`","lib.rs runner re-exports", "addition","U24"),
 ("NR58","`LeanDriver` gains `Copy`","command.rs::LeanDriver derive", "addition","TRACTS"),
 ("NR59","`Sort` derives `PartialOrd` and `Ord`","obligation.rs::Sort derive", "addition","TRACTS"),
 ("NR60","`InvocationError` payloads and conversions","command.rs::InvocationError variants/Display/Error", "breaking","ERRORS"),
 ("NR61","`ArtifactError` payloads and conversions","artifact.rs::ArtifactError variants + From<io::Error>/From<InvocationError>", "breaking","ERRORS"),
 ("NR62","`ObligationError`/`SignatureError` payloads and conversions","obligation.rs::ObligationError + From<SignatureError>; signature.rs::SignatureError", "breaking","ERRORS"),
 ("NR63","`ProofBridge::certificate` signature/return change","proof_bridge.rs::ProofBridge::certificate", "breaking","U10_CERT"),
 ("NR64","error Display/Error trait impls and TrustError payloads: TrustError::Invalid(ObligationError), TrustError::Mismatch { expected: String, found: Option<String> }, TrustError::ArtifactMismatch { expected: String, found: Option<String> }","command/artifact/obligation/signature/trust Display+Error; ArtifactError From<std::io::Error> + From<InvocationError>; ObligationError From<SignatureError>; LeanTheorem From<&Obligation>", "breaking","ERRORS"),
]

def resolve(dest):
    if dest.startswith("not-a-change:"):
        return dest
    return K[dest]

def main():
    # U19 key alias to existing bullet
    K["U19_HASH"] = "`Hash` for `Term` is new and iterative"
    check_keys()
    recs = json.loads(RECORDS.read_text())
    raw = recs["raw"]; source = recs["source"]; fixture = recs["fixture"]
    if len(raw) != 295 or len(source) != 276 or len(fixture) != 19:
        raise SystemExit("unexpected retained extraction counts")
    if len(RAW) != len(source):
        raise SystemExit(f"RAW annotation count {len(RAW)} != {len(source)}")
    # Partition verification
    sk = {(r["file"],r["side"],r["occurrence"]) for r in source}
    fk = {(r["file"],r["side"],r["occurrence"]) for r in fixture}
    rk = {(r["file"],r["side"],r["occurrence"]) for r in raw}
    if sk & fk or sk | fk != rk or len(rk) != len(raw):
        raise SystemExit("source/fixture partition mismatch")
    lines = []
    lines.append("# U23/U31 — final cumulative `pub`-line API map\n")
    lines.append("Base `2453b82d0eac9125e8d84b4a8eeaed97ad152477` → head `4312216c1cf855edad54e21ec7da8353e7b9418e`.")
    lines.append("Machine extraction oracle: `docs/plans/u31-mutations/api-records.json` (SHA-256 `e2bcbc853b7f7627f98d62edc71574d8a53db4ed6fb9134a94833ab2cc474e02`).")
    lines.append("Extraction command/scope: `git diff --unified=0 2453b82d0eac9125e8d84b4a8eeaed97ad152477 4312216c1cf855edad54e21ec7da8353e7b9418e -- karpal-verify/src karpal-verify/tests` then select changed lines matching exactly `^[+-]\\s*pub `; occurrence is counted per `(file, side)`. `source` is paths under `karpal-verify/src` (276 lines, 17 files); `fixture` is paths under `karpal-verify/tests` (19 lines, 3 files). Reproduce with `docs/plans/u31-mutations/extract_api.py` and check with `docs/plans/u31-mutations/check_u23_map.py`.")
    lines.append("")
    lines.append("## Counts\n")
    lines.append("- Raw `pub`-line diff: **295 = 238 additions + 57 removals** (20 files).")
    lines.append("- Production-source-only scope: **276 = 219 additions + 57 removals** (17 files).")
    lines.append("- Test/fixture scope classified separately (not public API): **19 = 19 additions + 0 removals** (3 files under `karpal-verify/tests`).")
    kinds = {}
    for (kind,_), r in zip(RAW, source):
        kinds[kind] = kinds.get(kind,0)+1
    lines.append("- Production classification: " + ", ".join(f"**{k} {v}**" for k,v in sorted(kinds.items())) + ".")
    lines.append("- Test/fixture classification: **test-fixture-non-api 19**.")
    for k in ["not-a-change: re-export list regrouping; changed members are inventoried in the non-regex root-export table"]:
        pass
    lines.append("")
    lines.append("Rows are keyed by **file / side / occurrence** (occurrence is counted per file and per side), not by text, because identical field lines repeat. Every row maps exactly once to a current `[Unreleased]` CHANGELOG bullet key or an explicit `not-a-change` reason; `check_u23_map.py` resolves each destination in `CHANGELOG.md`.")
    lines.append("")
    lines.append("## Production source rows (276)\n")
    lines.append("| key | file | side | occ | line | kind | destination |")
    lines.append("|---|---|---|---:|---|---|---|")
    order = { (r["file"],r["side"],r["occurrence"]): r for r in raw }
    for i,r in enumerate(source):
        kind,dest=RAW[i]
        lines.append(f"| P{i+1:03} | `{r['file']}` | `{r['side']}` | {r['occurrence']} | `{r['text']}` | {kind} | {resolve(dest)} |")
    lines.append("")
    lines.append("## Test/fixture rows (19, not public API)\n")
    lines.append("| key | file | side | occ | line | kind | destination |")
    lines.append("|---|---|---|---:|---|---|---|")
    for j,r in enumerate(fixture):
        lines.append(f"| F{j+1:02} | `{r['file']}` | `{r['side']}` | {r['occurrence']} | `{r['text']}` | test-fixture-non-api | not-a-change: test/fixture-only helper line; not public production API (U31 scope separation) |")
    lines.append("")
    lines.append("## Non-regex API inventory (multiline signatures, variants/payloads, trait impls, root exports)\n")
    lines.append("These groups are outside the `^[+-]\\s*pub` extract; each still resolves to an existing `[Unreleased]` CHANGELOG bullet or explicit reason.")
    lines.append("")
    lines.append("| id | group | location / evidence | classification | destination |")
    lines.append("|---|---|---|---|---|")
    for id,group,loc,cls,dest in INVENTORY:
        lines.append(f"| {id} | {group} | {loc} | {cls} | {resolve(dest)} |")
    lines.append("")
    lines.append("### Explicit non-change / private/not-exported notes\n")
    lines.append("- Re-export list regrouping rows (`lib.rs` `pub use ...::{` lines) are `not-a-change`; their newly exported members are checked in the non-regex root-export rows and map to their defining bullets.")
    lines.append("- `ExecutionRejection` is `pub(crate)` and `ObservedExecution` is private: they are not exported API. Their externally visible effects are `ExecutionResult::rejection_reason()` (`foreign plan` / wrong-subject reason), `TrustError::Rejected { reason }` precedence, and report rejection checks; mapped to the U24 migration bullet.")
    lines.append("- `report::RowOutcome` is public at `karpal_verify::report::RowOutcome`, not re-exported at the crate root; `json::{JsonRecordError, JsonObjectWork, JsonWorkReport, key_comparison_bound, decode_*}` are public at `karpal_verify::json`, not root re-exports. Actual root exports are the `pub use` list in `karpal-verify/src/lib.rs` and `karpal-std/src/lib.rs`.")
    lines.append("- `CheckingInvocation` is an `ExecutionAuthority` variant, not a standalone root item. `UnsupportedDriver`/`NonUtf8Path` are `InvocationError` variants (and `ArtifactError::NonUtf8Path` is the distinct record-path variant). `ArtifactRecord` was already a crate-root export at base `2453b82`; only `ArtifactKind` and `ArtifactError` are new artifact root exports. The five actual new law-marker root exports are `HasIdentity`, `LeftDistributes`, `RightDistributes`, `LeftAnnihilates` and `RightAnnihilates`; `HasLeftIdentity`/`HasRightIdentity` remain module-only.")
    lines.append("- `tests/common/mod.rs` strict child traversal is explicitly test-only, not a new public runtime contract; recorded in the U30 bullet.")
    lines.append("")
    MAP.write_text("\n".join(lines))

if __name__ == "__main__":
    main()
