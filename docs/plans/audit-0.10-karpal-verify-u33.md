# Plan r2 — U33: JSON transcript policy and direct-certificate identity (R6 #2, #3)

Unit of `audit-0.10-karpal-verify-r6-fix-round.md`, after U32. Base: current `chore/audit-karpal-verify` with U32 merged. Worktree `/home/lucien/worktrees/Karpal/verify-u33`, branch `verify-u33`.

R2 requires exact backend-specific identity parity, streaming policy evaluation, and explicit case/whitespace/counting semantics.

## Oracle (binding)

- R6 #2: `{"severity":"info","message":"M.lean:5:2: error: type mismatch"}` and `{"severity":"warning","message":"ok","data":"declaration uses sorry"}` currently certify and report success. The public transcript policy is binding across JSON and plain text: any line containing an admission is untrusted and any error marker counts as an error. Apply it to every decoded JSON string VALUE, including auxiliary fields and escaped forms, without weakening strict top-level diagnostic selection.
- R6 #3: changing a bound plan to `obligation_id = Some(9)` still issues direct `certificate_for(0, &o)` while `check_slot` is `WrongSlot("position")`. Copying identical bound `M.lean` bytes to `Other.lean` and changing input/operand similarly issues a direct certificate while slot/module checks reject `module name`. Direct issuance must not bypass administrative position/module identity checks.

## Design (binding)

### 1. Streaming policy over decoded JSON string values

Extend the strict iterative JSON parser with a **per-record streaming policy accumulator**, not a returned vector of decoded strings. Evaluate each decoded string VALUE as it is parsed (excluding object keys), but commit policy flags only after complete structural and diagnostic validation succeeds.

- Do not retain every decoded value or duplicate a whole transcript in memory. Preserve the public decoder, existing work instrumentation, no_std/alloc discipline and bounded memory. Malformed candidates produce no partial admission/error effects.
- Matching is ASCII-case-insensitive. Admission is `sorry` anywhere in any decoded value. Error markers are `: error:` anywhere or `error:` at the start of a decoded value or after leading whitespace within that value. Decoded multiline values such as `"ok\n  ERROR: failed"` therefore match; escaped line breaks cannot hide a leading marker.
- Aggregate once per ORIGINAL PHYSICAL RECORD, never per decoded line/value. One record can set both admission and error flags. If severity is already `error`, keep the original error diagnostic and do not add a duplicate; otherwise an error flag adds exactly one synthetic error diagnostic. Auxiliary metadata must not invent theorem hits or physical locations; preserve top-level message attribution.
- Keep top-level `severity`/`message` selection, root-array refusal, duplicate handling, depth/work bounds and strict routing. Benign keys containing `sorry` or error-marker forms do not themselves create policy effects. Valid info/warning/error controls remain accepted.

### 2. Direct certificate identity matches consumption exactly

After the existing private rejection → unobserved → execution changed → unbound → not checking → backend checks, and before statement/artifact/certificate issuance:

- **SMT/Kani:** require `binding.position() == plan.obligation_id == Some(position)`. Missing IDs and unequal IDs are `TrustError::Mismatch` with position detail.
- **Lean:** require both positions `None`; the requested `position` indexes the ordered theorem digests. Require a present `binding.module()` identity and reuse `validate_module_path_and_operand` (`report.rs:339–435`) for the current checked path and operand, including LakeEnv’s project-relative module and three ordered inputs. Do not substitute a path-stem-only check.
- Preserve binding position, ordered theorem digest, observed artifact digest, transcript trust and `CheckingInvocation` requirements. Do not weaken receipt integrity or turn changed plan data into a new execution authority.

## Tests (write first)

Create `karpal-verify/tests/json_transcript_policy.rs` with `#![cfg(feature = "std")]` and direct certificate tests in owning runner/invocation suites:

1. `json_auxiliary_error_and_sorry_never_certify` — exact R6 records on stdout and stderr, bound direct certificate and full report; include plain-text and ordinary JSON admission controls.
2. `json_policy_covers_nested_escaped_and_multiline_values_but_not_keys` — nested auxiliary values, `\u0073orry`, escaped error text and `"ok\n  ERROR: failed"` fail closed; benign keys containing both forms with benign values do not create policy effects. Assert exact one-record admission/error counts and one-synthetic-error rule, simultaneous admission+marker, and already-error severity without duplication.
3. `malformed_json_has_no_partial_policy_effects` — malformed candidates, root arrays, duplicates, depth/whitespace errors and work bound remain unchanged; no partial admission/error count or synthetic diagnostic appears. Valid selection/attribution controls pass.
4. `direct_certificate_requires_smt_kani_position` — exact `Some(9)` and absent-ID cases return position `Mismatch`; original controls certify. Include a nonzero-row case and a mutant that checks only unequal `Some` IDs, so absent IDs cannot bypass.
5. `direct_certificate_requires_lean_module_identity` — exact Other.lean case with identical bytes returns module-name mismatch and slot/module rejection; original M.lean and matching-ID Lean controls still certify. Include LakeEnv relative module and three ordered inputs, and a Lean plan whose positions are not both `None`.
6. `receipt_precedence_precedes_identity` — rejection, unobserved, execution changed, unbound and not checking all take precedence over the new identity checks.

Use file-reading fixtures only; no external provers. Record RED→GREEN for both exact R6 cases and preserve existing controls.

## File list

- `karpal-verify/src/json.rs` — streaming policy accumulator and tests.
- `karpal-verify/src/runner.rs` — JSON policy and direct identity checks.
- `karpal-verify/src/report.rs` — reuse `validate_module_path_and_operand` for direct Lean identity; no U34 attribution changes.
- `karpal-verify/tests/json_transcript_policy.rs` — new.
- Owning runner/report/invocation tests as needed.

Out of scope: U32 literal sanitization, U34 theorem-map integrity, U35 allocation work, U36 API/CHANGELOG.

## Mutants (matched controls green)

- `json_policy_checks_message_only` — the auxiliary `sorry` witness returns (the info `: error:` marker is already visible in `message` and is not a distinguishing witness for this mutant).
- `json_policy_ignores_nested_or_escaped_values` — nested/escaped/multiline witnesses fail.
- `json_policy_counts_every_value_separately` — one-record versus per-value oracle fails.
- `json_keys_counted_as_values` — benign key/admission control fails.
- `json_malformed_partial_policy_committed` — malformed record incorrectly increments counts or adds a synthetic error.
- `direct_position_checks_only_unequal_some_ids` — absent-ID SMT/Kani witness bypasses and fails the test.
- `direct_lean_positions_not_required_none` — non-None Lean position witness fails.
- `direct_module_path_not_checked` — Other.lean witness returns.
- `identity_checked_before_receipt` — receipt-precedence witness fails.

Compile failures and anchor misses are separate; survivors need in-domain witnesses or equivalence arguments.

## Completion gates

Use fresh `target/gates/u33-<attempt>` logs and producer-owned exits:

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
12. `cargo test -p karpal-verify --test json_transcript_policy`.

Implementer runs NO git commands and leaves dirty. Orchestrator owns independent reviews, mutations, integrated merge gates and final commit/merge/push.

## Report

Exact JSON policy/counts and direct identity outcomes, receipt precedence, valid controls, mutation classifications, all exits/totals, files touched and ambiguities. No external provers.
