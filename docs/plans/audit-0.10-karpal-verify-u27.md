# Plan r3 — karpal-verify unit U27: strict, bounded Lean/SMT transcript grammars (R5 #10–13 + U28 diagnostic follow-up)

Unit of `audit-0.10-karpal-verify-r5-fix-round.md`. Base: current `chore/audit-karpal-verify` after U26 and U24 (shared `runner.rs`). Worktree `/home/lucien/worktrees/Karpal/verify-u27`, branch `verify-u27`.

**Revision note (r3).** Independent review found that decoder-only strictness would leave runner framing, root arrays, identity attribution and work/deadline oracles incomplete. R2 specified original-line framing, module-aware consumption, exact errors/depth and deterministic evidence. R3 makes JSON precedence disjoint from bracketed locations, gives the work bound a concrete formula, separates iterative depth refusal from recursion abort, and defines context-relative versus qualified attribution and completion-marker semantics. No external provers are run.

## Oracle (binding)

- #10: `pos:-`, NBSP and nested duplicates pass and certify false.
- #11: BOM before a top-level Lean error hides it and certifies false.
- #12: 16,384 nested arrays abort a 2 MiB thread (exit 134).
- #13: multiline SMT reason blocks certify with empty non-response lines.
- Runner additions: leading/trailing NBSP on either stream, root-array error diagnostics, and whitespace-before-BOM must not bypass the strict decoder.
- U28 follow-up: a JSON error `{"severity":"error","message":"theorem «law_one» failed"}` must attribute to allocated theorem `law_one` under qualified witness `«M».«law_one»` (normalized `M.law_one`), not to raw obligation `law-one` or an unrelated module.

## Design (binding)

### 1. Strict JSON value grammar, exact errors and depth

Accepted values: objects with unique keys at every depth, arrays, valid strings/escapes/surrogate pairs, exact numbers `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`, and `true`/`false`/`null`. Only space/tab/CR/LF are JSON whitespace. No NBSP/other Unicode whitespace, comments, trailing text, leading zeros, NaN/Infinity, `+`, empty fractions/exponents or number-like runs.

`JsonRecordError` is extended explicitly:

- `Incomplete` for an unclosed record;
- `NotDiagnostic` for a structurally valid value that is not a diagnostic object;
- `Duplicate` for a duplicate key, including escaped-equivalent keys;
- `Malformed { reason: &'static str }` for every other grammar violation;
- `DepthExceeded { depth: usize }` when simultaneously open containers exceed 64.

All payload types preserve `Copy` where the existing enum has it; `Malformed` uses a static reason rather than allocated input. Semantic `NotDiagnostic` is deferred until STRUCTURAL validation completes: `{"severity":false,"v":-}` is `Malformed` (number), `{"severity":false,"severity":"ok"}` is `Duplicate`, and only a fully valid root array or non-string requested field becomes `NotDiagnostic`.

The FIRST encountered error in left-to-right parsing wins. `Ok(None)` for an absent depth-1 field is returned only after the entire object validates. Duplicate detection occurs when the duplicate key is read; it need not validate the remaining value. Error precedence is not inferred from tests alone—document it.

Depth is the number of simultaneously open containers, INCLUDING the root: primitive depth 0, root object/array depth 1, nested container depth parent+1, siblings reset after close. Empty containers count once. Depth 64 is accepted; 65 returns `DepthExceeded { depth: 65 }` without recursion or abort.

`decode_top_level_string_field` requires exactly one complete top-level object. A root array returns `NotDiagnostic`; trailing text, duplicate keys, invalid values and excess depth follow the variants above. An initial U+FEFF is `Malformed`, never silent commentary.

### 2. Runner-level physical-line framing and root arrays

For each ORIGINAL physical line (no Unicode trim):

1. Find the first Unicode-nonwhitespace character for CANDIDATE detection only. Leading Unicode whitespace does not remove content.
2. If it is `{` or U+FEFF, require the strict decoder on the ORIGINAL bytes BEFORE any plain-text fallback. A root object is never reclassified by the permissive plain-text helper.
3. If it is `[`, first try ONLY an anchored bracket-prefixed location grammar: `^\[[^\]"]+\]:[0-9]+:[0-9]+: (info|warning|error): ` with mandatory numeric coordinates and exact severity delimiters. Double quotes are forbidden inside the bracketed filename, making this grammar disjoint from JSON strings and valid JSON arrays. If that does not match, treat the line as a JSON candidate and require the strict decoder, which rejects a root array. There is no fallback through the permissive helper.
4. Otherwise use the existing plain-text parser.
5. Pass the whole original line to the decoder so leading, internal and trailing non-JSON whitespace are rejected on BOTH streams. Whitespace before BOM is included. Decoder acceptance of LF whitespace is distinct from runner-level physical-record splitting.

`parse_lean_output` records malformed/error state and rejects certification for these cases. Decoder failure is not enough: tests assert malformed count, error count and trust/certificate outcome.

### 3. Bounded work, not wall-clock thresholds

Parsing is iterative and keyed by depth. Instrument ACTUAL `Eq` and `Ord` key-comparison invocations (shared by the mutant), not merely insertions. Each object's `key_comparisons` must satisfy `<= 4 * k * ceil(log2(k + 1)) + 8` for k keys, an explicit conservative `O(k log k)` bound that permits the alloc-compatible ordered set while rejecting quadratic rescans. Assert this formula for top-level and nested wide objects, including the retained 97,928-byte/9,000-key fixture. Do not use wall-clock thresholds.

The exact 32,808-byte/16,384-deep R5 record returns bounded untrusted output on a 2 MiB child thread, with parent assertions on exit and semantic result. Deleting the ITERATIVE depth guard must fail typed-boundary and semantic-untrusted assertions; it is NOT expected to abort. Only unguarded recursion uses the child-abort classification: the CONTROL exits normally WITH a completion marker, while the unguarded-recursion mutant terminates abnormally WITHOUT that marker. A zero-test or early-exit child cannot pass. Reintroducing bounded recursion with the same 64-depth guard is classified separately and may be behaviorally equivalent, not automatically a kill.

### 4. SMT reason blocks before normalization

The block collector preserves raw physical line content, terminators and line count. A reason block must be one physical line AND pass the raw inner-value check before trim: exactly one allowed value (`incomplete`, `memout`, `timeout`, `unknown`), bare or quoted, with no parenthesis/newline/extra token.

Test CR, LF and CRLF independently before, inside and after bare and quoted values, requiring `reason_unknown=None`, nonempty non-response evidence and `Untrusted`. A CRLF outside a valid single-line block remains accepted. A CRLF-only mutant at a normalized helper is not a valid distinguishing anchor; test the pre-normalization path or classify it as equivalent.

### 5. Quote- and module-aware diagnostic attribution

Provide a module-aware consumption seam that takes the raw module name and `LeanExport` metadata (allocated `theorem_name`, `obligation_name`, witness and physical spans). Normalize each quoted component by stripping ONE outer `«`/`»` pair for comparison only; raw metadata is unchanged. Split qualified references only at dots OUTSIDE guillemets, so `A.B C` and spaces inside a quoted module remain one component.

Attribution distinguishes context-relative from qualified identity:
- Unqualified `theorem «law_one» failed` resolves relative to the SUPPLIED CHECKED MODULE (M in the positive control); it cannot intrinsically distinguish an otherwise identical N context.
- Qualified `«M».«law_one»` normalizes to `M.law_one` and matches `LeanTheorem.witness_ref("M")` normalized to `M.law_one`, rejects N and any conflicting physical span.
- Qualified `«A.B C».«law_one»` preserves its quoted component boundaries.
- A quoted component containing whitespace or an internal underscore token cannot create a spurious bare hit.

Assert exact parser-level hit strings AND context-resolved attribution through both report consumers. Test `law-one` and `law+one` independently as `law_one` and `law_one__d0`. A deliberately suffix-only legacy helper, if retained, must be named/documented as such rather than claiming module awareness.

Token tests use locationless JSON error diagnostics and assert exact per-diagnostic and aggregate hits. Name matches override line fallback. Physical header/proof/outside/wrong-theorem spans are tested separately; JSON supplies no line and no span is invented. An absent name or malformed quoted name may use the documented physical-line fallback; a well-formed but UNMATCHED name may not. Wrong theorem names cannot claim attribution.

## Tests (write first; exact oracles and placement)

Create `karpal-verify/tests/transcript_grammar.rs` with `#![cfg(feature = "std")]` and owning JSON module tests for alloc-compatible helpers:

1. `json_rejects_every_malformed_number_production` — invalid/valid zero, negative zero, fraction and exponent cases, including signed leading zeros.
2. `json_accepts_only_json_whitespace` — leading/internal/trailing NBSP and other Unicode whitespace on both streams; space/tab/CR/LF accepted.
3. `json_rejects_duplicate_keys_at_every_depth` — top-level/nested/escaped-equivalent duplicates and same-key siblings versus distinct-depth controls.
4. `json_depth_and_errors_are_exact` — primitive/root/empty/mixed/sibling boundaries at 64/65, plus exact `Incomplete`, `NotDiagnostic`, `Duplicate`, `Malformed`, `DepthExceeded` precedence and absent-key `Ok(None)`.
5. `runner_rejects_root_array_and_bom_candidates` — exact root-array error on both streams, BOM and whitespace-before-BOM. Include `{"message":"file:1:2: info: ok","severity":"error"}` and its array-wrapped form to prove plain text cannot preempt JSON, and `["]:1:2: info: ok",{"severity":"error","message":"failed"}]` to prove a valid array cannot match the bracket-location grammar. Include anchored numeric bracket-location controls and the `plain_text_preempts_json` mutant.
6. `json_depth_is_bounded_without_process_abort` — exact 32,808-byte record on a 2 MiB child: parent requires bounded untrusted result and no abort 134.
7. `duplicate_key_work_is_deterministic_and_linear` — top-level and nested wide objects, including 9,000 keys, with exact counter bounds and one valid diagnostic.
8. `smt_reason_rejects_raw_newlines_before_trimming` — exact #13 plus CR/LF/CRLF positions and quoted variants; valid single-line and outside-CRLF controls.
9. `quoted_theorem_diagnostics_are_quote_and_module_aware` — exact JSON error input, unqualified context-relative M, qualified M versus N including conflicting spans, `A.B C` boundaries, whitespace/internal-token negatives, `law-one`/`law+one`, header/proof/outside/wrong-theorem spans and absent/malformed/unmatched-name fallback rules.
10. `strict_parser_preserves_plain_text_and_deadline_precedence` — ordinary diagnostics, valid JSON error/admission controls, genuine bound local fixtures, and deterministic Lean before/at/after expiry in runner-owned tests using U26's hook.

Update `transcript_authority`, `json_validity`, `runner_policy`, `snapshots`, `deadlines` and owning JSON tests for these outcomes; preserve valid trusted controls and U24 refusal precedence.

## File list

- `karpal-verify/src/json.rs` and its tests.
- `karpal-verify/src/runner.rs` — physical framing, SMT pre-normalization, module-aware attribution and runner-owned deadline tests.
- `karpal-verify/src/report.rs` — ONLY module-aware consumption call-sites and tests, not U25's report algebra.
- `karpal-verify/tests/transcript_grammar.rs` — new.
- `karpal-verify/tests/{transcript_authority,json_validity,runner_policy,snapshots,deadlines}.rs` — exact strict-outcome and runner-hook updates.

Out of scope: U26 invocation mechanics, U24 receipt internals, U25 report algebra, U28/U29/U30 implementation, CHANGELOG and API map.

## Mutants (matched controls green; named test failure or separately classified child abort)

- `json_number_like_run_accepted`, `json_leading_zero_accepted`, `json_exponent_sign_or_digits_not_checked`, `json_nbsp_accepted`, `json_trailing_nbsp_accepted` — tests 1–2 fail on both streams.
- `json_duplicate_nested_keys_allowed`, `json_duplicate_escaped_keys_allowed`, `json_depth_check_removed`, `json_root_container_not_counted` — tests 3–4/6 fail.
- `runner_root_array_falls_back_to_text`, `runner_unicode_trim_before_decode`, `runner_bom_after_whitespace_ignored` — test 5 fails with exact counts/trust.
- `json_trailing_text_allowed`, `json_unpaired_surrogate_allowed`, `json_error_precedence_changed` — tests 4–5 fail with exact variants and explicit trailing-text, invalid-escape, missing-separator, incomplete-literal and valid-surrogate inputs.
- `plain_text_preempts_json` — test 5's object and array-wrapped error witnesses fail on both streams.
- `duplicate_keys_quadratic_rescan` — deterministic counter test 7 fails; no wall-clock criterion.
- `json_depth_guard_deleted_iteratively` — test 4/6 fails typed-boundary and semantic-untrusted assertions, not an abort requirement.
- `json_recursive_skip_value_unguarded` — parent test 6 requires normal control completion WITH a marker and abnormal mutant termination WITHOUT it; bounded recursive traversal is separately classified, not counted as an automatic kill.
- `smt_reason_trimmed_before_newline_check`, `smt_reason_crlf_allowed` — test 8 fails on the pre-normalization path.
- `quoted_theorem_token_not_normalized`, `quoted_module_witness_not_normalized`, `module_awareness_dropped`, `quote_unaware_dot_split`, `name_match_does_not_override_line_fallback` — test 9 fails with exact per-diagnostic/aggregate attribution.
- `lean_final_deadline_check_removed` — deterministic runner-owned test 10 fails before/at/after boundaries.

Compile failures and anchor misses are separate classifications. Any survivor needs an in-domain witness or path-by-path equivalence argument.

## Completion gates

Use fresh `target/gates/u27-<attempt>` labels, complete logs and producer-owned exit lines, with `RUSTUP_TOOLCHAIN=nightly-2026-12-11` inline on every cargo command:

1. `cargo test -p karpal-verify`.
2. Runner suites `snapshots`, `deadlines`, `runner_policy` three times.
3. `cargo test -p karpal-verify --features amari`.
4. `cargo test -p karpal-verify --no-default-features --features alloc --lib`.
5. `cargo test -p karpal-verify --doc`.
6. `cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings`.
7. `cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings`.
8. `cargo fmt --all --check`.
9. `cargo test --workspace`.
10. `cargo clippy -p karpal-schubert-types --lib -- -D warnings`.
11. `cargo build --no-default-features -p karpal-verify`.

Regression tests require RED→GREEN; existing controls are green-before/green-after. Fixtures only. The implementer runs NO git commands and leaves dirty. The orchestrator performs spec/quality reviews, adapted replay, independent mutations and integrated gates, and alone records final SHA/commit/merge.

## Report

Per finding and U28 follow-up: exact grammar/framing outcomes; error/depth/work bounds; module-aware attribution; deterministic deadline evidence; mutation classifications; all 11 exits and totals; files touched; ambiguities. No external provers are run.
