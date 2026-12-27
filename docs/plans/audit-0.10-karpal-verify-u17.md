# Plan — karpal-verify unit U17: transcript grammars and trust (crate 10, R4 fixes for P1 #6, #7, #8; P2 #13; plus U22's two test gaps)

Unit of `audit-0.10-karpal-verify-plan.md`. Fixes R4 findings 6, 7, 8, 13 (report https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759245180, triage https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759356667), closes the two test gaps U22 recorded (`stored_status_trusted`, `kani_exit_trusted`; `docs/plans/audit-0.10-karpal-verify-u22-mutation-ledger.md`), and the `CHANGELOG.md` lines they imply. Base: the tip that contains U15 (bindings) and U16 (slot checks — it reads `is_trusted_success()` and must keep working unchanged). Runs in parallel with U16 on disjoint files.

## Oracle (binding)

1. The reviewer's probe, replayed against **your** HEAD from a scratch `git worktree add --detach /tmp/u17-scratch <your HEAD>`: `bash /tmp/verify-r4-astra-evidence/probe.sh` (prints `results.XXXXXX`; lines in `process.log` and `probe.log`). Use `/tmp/verify-r4-astra-evidence/probe/u15-r4-adapted.rs` (or U16's adaptation if it exists) as your starting copy; save yours as `/tmp/verify-r4-astra-evidence/probe/u17-r4-adapted.rs` and state every adaptation. Baseline at `98abe9b` (`results.Ul2aK3/`, re-confirmed `results.HKKNGm/`), `process.log`:
   - `smt-late Unsat trusted=true cert_false=true code=Some(0) … truncated=true size=4194304 …`
   - `smt-mid Unsat trusted=true cert_false=true code=Some(0) … truncated=true size=4194304 …`
   - `lean-late Success trusted=true cert_false=true code=Some(0) … truncated=true size=4194304 …`
   - `kani-late Success trusted=true cert_false=true code=Some(0) … truncated=true size=4194304 …`
   - `split Failure trusted=false cert_false=false code=Some(0) … truncated=true size=4194306 …` (already refused; must stay refused)
   - `traces`, first input `unsat\n(:reason-unknown\nsat\n(error "oops")\n)` → trusted and certified (the trace lines are in `probe.log`; quote the lines you replay).
   - `probe.log`: `cache success=true counts(ok/fail/unrun)=1/0/0 failed=[] module_cert=true rowcerts=[(true, true)]` and `cached failures: ["M.alpha"]` — a stale `sat` cache beside a fresh `unsat`, and a clean Lean transcript with a cached error, both certify; the report's diagnostics come from the cache (R4 #13).
2. The reviewer's `more.py` has no mutant for this unit. U22's ledger lists two gaps that are yours to close: `stored_status_trusted` (`runner.rs`: `if classify_status(self.plan.kind, true, &self.stdout, &self.stderr) != self.status { return false; }` removed → no test failed) and `kani_exit_trusted` (`if self.exit_code != Some(0) { return false; }` → `if self.exit_code.is_none() {` → no test failed). The R3 harness `/tmp/verify-wave2/mutations-u22.py` holds the exact edits.

After this unit the four `*-late`/`-mid` lines read `trusted=false cert_false=false` (status and code unchanged — the run happened; only trust changes); `split` unchanged; every `traces` input is refused (`trusted=false`); `cache success=false` with `failed=["smt:M.alpha"]` and the module untrusted, and the report's diagnostics equal those regenerated from the transcript (a clean Lean transcript lists none).

## Operator directives (binding)

- **An incomplete stream is not evidence.** `output_truncated` alone makes a run untrusted, whatever the retained prefix says. Byte capture and lossy presentation stay distinct: the cap counts bytes; the text may be longer after lossy conversion; the flag is set when any byte was dropped.
- **A transcript is a grammar, not a bag of substrings.** SMT stdout is one status and at most one block whose content is exactly one allowed reason value or — after `sat` — a model; a Lean JSON line is one complete top-level object whose `severity` and `message` are top-level string fields, with nothing after it; an undecodable `{`-line is malformed and makes the run untrusted.
- **Caches are checked, never consulted.** Trust is recomputed from the transcript (U11); a stored parse that contradicts the recomputation makes the run untrusted (W10's equality requirement, now enforced); report diagnostics are regenerated from the transcript, never read from a cache.
- Breaking API changes are acceptable and get a `CHANGELOG.md` line. Never weaken an assertion, never disable a test, never add a fixture that skips silently.

## Starting point (read at your base; verify each line before relying on it)

- `karpal-verify/src/runner.rs:167–199` (`is_trusted_success`): exit code, stored status vs `classify_status`, policy, then per-kind transcript check; `output_truncated` is never consulted; the stored `smt_output`/`lean_output` are never compared with the recomputation; `:433–470` (`StreamCapture`): byte-capped capture, `OUTPUT_CAP = 4 MiB` (`:32`), lossy conversion at `:534–535`.
- `:874–962` (`parse_smt_output`): a balanced `(:reason-unknown …)` block is accepted after any status and its inner text stored as `reason_unknown` with no value grammar (`:936–946`); `:847–858` (`kani_completion_records`).
- `:1129–1166` (`parse_lean_output`): a line starting with `{` is decoded by `decode_json_string_value(trimmed, "severity"/"message")` — first substring match anywhere in the line (`karpal-verify/src/json.rs:52–75`) — with nothing checking that the object closes or that anything follows it; `malformed_lines` are recorded but do not affect trust (`:190–194`: `error_count() == 0 && sorry_count() == 0`).
- `karpal-verify/src/report.rs` reads `result.lean_output` / `result.smt_output` (the stored caches) for diagnostics, theorem failures and the failure list — coordinates with U16's slot check; **change only the source of the diagnostics** (recomputed from the transcript), not the consumption logic.
- `karpal-verify/tests/transcript_authority.rs:447–466`: the test positively requires ignoring a stale SMT parse — it is **adapted** to require the opposite (`a_stale_parse_cache_makes_the_run_untrusted`), never deleted.

## Design (binding)

### 1. Trust (`runner.rs`, `is_trusted_success`)

In this order: (0) `output_truncated` → `false`; (1) exit code is `Some(0)`; (2) stored status equals `classify_status(kind, true, stdout, stderr)`; (2b) for SMT, if `self.smt_output` is `Some(cache)` it must equal `parse_smt_output(&self.stdout, &self.stderr)`, for Lean likewise with `parse_lean_output` — a present cache that contradicts the transcript → `false` (`None` is allowed: an absent cache is not a contradiction); (3) policy accepts the status; (4) the per-kind grammar below. Add `pub fn parsed_smt_output(&self) -> Option<SmtOutput>` and `pub fn parsed_lean_output(&self) -> Option<LeanOutput>` (recomputed; `None` for the other kinds) and make `report.rs` use them wherever it read the caches.

### 2. SMT grammar (`parse_smt_output`)

- `pub const SMT_REASON_UNKNOWN_VALUES: [&str; 4] = ["incomplete", "memout", "timeout", "unknown"];`
- A `(:reason-unknown <value>)` block is accepted only if, after the prefix, its inner text is exactly one bare allowed symbol or exactly one JSON-style quoted string whose decoded content (reuse `json::decode` of a string literal — add `json::decode_quoted_string(&str) -> Option<String>` if needed) is an allowed symbol, with no other token, no parenthesis, no newline inside. Anything else (a nested `(error …)`, a second status keyword, several tokens, an unknown value) sends the whole block to `non_response_lines` and clears `reason_unknown`.
- The block is still at most one and only after a status; a `(model …)` block only after `sat`; every other line is `non_response_lines`, as today. `verdict()` and `is_trusted_success` treat a non-empty `non_response_lines` as untrusted (already so).

### 3. Lean grammar (`json.rs`, `parse_lean_output`)

- `json::decode_top_level_string_field(record: &str, key: &str) -> Result<Option<String>, JsonRecordError>` operates on a **complete** JSON object: a single tokenizer walks the text tracking string state and nesting depth; top-level keys are those at depth 1; a key's value must be a JSON string (decoded with the existing escape decoder) or the record is `NotDiagnostic` (a nested object/array/number/bool/null where a string is required); a duplicate top-level key is `Duplicate`; a text that is not exactly one object — trailing non-whitespace after the closing brace, an unclosed object, a stray token before it — is `Incomplete`. Nested objects never contribute fields.
- `parse_lean_output`: a line whose first non-whitespace character is `{` must decode as exactly one complete record whose top-level `severity` is one of `info | warning | error` and whose top-level `message` is a string; otherwise the line is pushed to `malformed_lines` **and counts as an error** (so the run is untrusted): add `malformed_count()`/keep `error_count()` as the sum of `error` diagnostics and malformed records, and say so in its doc. Non-`{` lines keep today's handling (text `error:`/`sorry`).
- `LeanOutput` gains nothing public unless needed; its doc states that malformed JSON is an error.

### 4. Kani

No parser change (`VERIFICATION:- SUCCESSFUL` with no `FAILED`); the exit-code requirement is pinned by a test (below).

### 5. CHANGELOG

One contiguous block of `karpal-verify —` bullets immediately after the U16 block (or U15's if U16 has not landed when you write yours — state which) in `### Changed (0.10 audit)`: truncated transcripts are never trusted; the SMT reason-block grammar and `SMT_REASON_UNKNOWN_VALUES`; Lean JSON lines must be complete top-level records and malformed lines are errors (breaking: a transcript that used to be trusted with an undecodable `{`-line no longer is); a stored parse cache that contradicts the transcript makes the run untrusted, and `ExecutionResult::{parsed_smt_output, parsed_lean_output}` are new; report diagnostics are regenerated from the transcript.

## File list

`karpal-verify/src/runner.rs` (`is_trusted_success`, the two parsers, `kani_completion_records` only if a doc needs it, the two accessors), `karpal-verify/src/json.rs`, `karpal-verify/src/report.rs` (**only** the lines that read a stored cache for diagnostics — coordinate: U16 owns the rest of this file; keep your diff there minimal and list every line), `karpal-verify/tests/transcript_authority.rs`, `karpal-verify/tests/json_validity.rs`, `CHANGELOG.md`, `/tmp/verify-r4-astra-evidence/probe/u17-r4-adapted.rs`. If a file outside this list breaks, do **not** edit it — report the failure verbatim and stop.

## Mutants (each must die by test; a compile failure is not a kill)

1. `truncated_still_trusted` — remove step (0).
2. `reason_value_unchecked` — accept any inner text in the reason block.
3. `reason_nested_allowed` — accept a block whose inner text contains a parenthesis or newline.
4. `lean_json_substring_fields` — decode `severity`/`message` by first substring match again.
5. `lean_json_trailing_allowed` — accept trailing text after the closing brace.
6. `lean_malformed_trusted` — malformed lines no longer count as errors.
7. `cache_equality_dropped` — remove step (2b).
8. `stored_status_check_dropped` — U22's `stored_status_trusted` edit.
9. `kani_exit_check_dropped` — U22's `kani_exit_trusted` edit.
10. `diagnostics_from_cache` — `report.rs` reads the stored `lean_output` again.

## Tests (names are the contract; exact values)

In `karpal-verify/tests/transcript_authority.rs`:
- `a_truncated_transcript_is_never_trusted` — for each kind, the four reviewer shapes built in-process (pad so the retained bytes end exactly at the status keyword; put a contradictory token, admission, or `FAILED` beyond the cap): `output_truncated == true`, `is_trusted_success() == false`, `certificate_for(..)` is `Ok(None)` on a bound plan; and the `split` shape (cap splits a multi-byte character) stays refused with `output_truncated == true` while the retained text's byte length is `OUTPUT_CAP + 2` (state the exact number you observe).
- `a_reason_block_holds_exactly_one_allowed_value` — each of the four symbols, bare and quoted, is trusted (`reason_unknown == Some(symbol)`); each of `sat\n(:reason-unknown\nsat\n(error "oops")\n)`, `unsat\n(:reason-unknown\n(error "oops")\n)`, `unknown\n(:reason-unknown incomplete extra)`, `unknown\n(:reason-unknown "memout\n")`, `unknown\n(:reason-unknown (incomplete (theory x)))`, `unknown\n(:reason-unknown whatever)` is untrusted with the block in `non_response_lines`; the controls `unsat` alone, `( error "x")`, and an unsolicited `(model …)` after `unsat` keep today's outcomes.
- `lean_json_lines_are_complete_top_level_records` — trusted: `{"severity":"info","message":"ok"}`, a record with a nested object (`{"nested":{"severity":"info","message":"x"},"severity":"warning","message":"ok"}` decodes `warning`/`ok`), a record with spaces around keys and escaped top-level text that does **not** mention sorry; untrusted (with the reason asserted: `error_count() > 0` or `sorry_count() > 0` or `malformed` counted): a nested-only `severity` (`{"nested":{"severity":"info"},"severity":"error","message":"failed"}` is an **error** record, so trusted=false through `error_count`), a nested `message:"ok"` beside a top-level `"message":"uses \u0073orry"` on stderr (`sorry_count == 1`), `{"severity":"warning","message":"ok"}` with no closing brace, and `{"severity":"warning","message":"ok"} : error: sorry` (trailing text → malformed → error).
- `a_stale_parse_cache_makes_the_run_untrusted` — replaces the adapted U11 test: fresh `unsat` with a stored `sat` parse → `is_trusted_success() == false`; clean Lean transcript with a stored error parse → false; a `None` cache → today's result; an equal cache → trusted.
- `a_stored_status_that_contradicts_the_transcript_is_untrusted` — U22's gap: stored `Unsat`, transcript `sat` → false, for each kind.
- `a_kani_nonzero_exit_is_untrusted` — U22's gap: `VERIFICATION:- SUCCESSFUL` with exit 1 and with exit `None` → false.
- `diagnostics_are_regenerated_from_the_transcript` — a report built from a result whose stored Lean cache lists an error while the transcript is clean lists no diagnostics and is untrusted; and the reverse (clean cache, error transcript) lists the error.

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u17-<N>`, advanced on every retry)

```sh
bash -c 'set +e; G=target/gates/u17-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u17-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -5; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u17-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u17-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u17-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u17-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; head -20 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u17-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'
```

Read every gate's own `exit=` line; a rolled-up `&&` chain is not evidence. Pin `RUSTUP_TOOLCHAIN` inline on every line.

## Report

Final SHA; `git ls-remote origin refs/heads/verify-u17` (both push URLs must report it); every gate's `exit=` line; the adapted probe's `smt-mid`, `smt-late`, `lean-late`, `kani-late`, `split`, `traces` and `cache`/`cached failures` lines from a fresh scratch worktree; the mutant table (name → verdict → killing test, from `--- FAILED` lines); the CHANGELOG block's line range; every ambiguity you resolved and how, including any out-of-list file that broke (verbatim) and whether you edited it (you must not without the orchestrator's approval in the session).
