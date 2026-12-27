# Plan r2 — U32: backend literal and comment safety (R6 #1, #6)

Unit of `audit-0.10-karpal-verify-r6-fix-round.md`. Base: current `chore/audit-karpal-verify` after R6. Worktree `/home/lucien/worktrees/Karpal/verify-u32`, branch `verify-u32`.

R2 incorporates independent contract review: the exact directive sequence is `(get-model)`, promotion is name-specific and Amari-gated, the fixture ignores comments, and assertion-message preservation is binding.

## Oracle (binding)

- R6 #1: an Emergent obligation named `law\n(set-logic ALL)\n(assert false)\n(check-sat)\n(exit)` currently emits directives before the actual negation and promotes false with `Some(true)`. Ordinary `law` remains `Sat`/`Some(false)`. The same direct SMT exposure exists for property and origin summary text. No metadata spelling may change the SMT program.
- For declaration-free false and true controls, the exact non-comment sequence is `(set-logic ALL)`, `(assert (not false))` or `(assert (not true))`, `(check-sat)`, `(get-model)`, with **zero `(exit)` directives**. Preserve declarations, definitions and assumptions for general obligations.
- Full bound artifact→execution→Amari promotion is required for the malicious **name**. For each malicious property, crate name and item path, require direct single/bundle SMT export and comment-aware fixture evaluation while retaining the existing Lean CR/LF refusal. `obligation.rs::summary` embeds property, so verify both property and origin summary lines.
- R6 #6: obligation name `x\u{202e}` returns a Kani harness that the edition-2024 shim rejects with `unicode codepoint changing visible direction of text present in literal`. Successful export must compile or return a typed refusal. Direction controls in generated property comments must not leak either. Both defects are surviving bugs, not dismissed as pre-existing.

## Design (binding)

### 1. Inert SMT metadata comments

Introduce one shared comment-rendering path for `obligation.name`, `obligation.property` and `obligation.summary()` used by `render_validated_obligation`.

- Every metadata field becomes exactly one physical SMT comment line. Prohibited raw characters are CR, LF, NEL, U+007F, all C0/C1 controls, U+2028/U+2029, Unicode `Bidi_Control` including U+061C, U+200E/U+200F, and the Rust-relevant ranges U+202A..U+202E and U+2066..U+2069. Replace them deterministically with a visible safe placeholder or space. Semicolons and ordinary Unicode remain comment text, never syntax.
- The emitted script has exactly one actual `(set-logic ...)`, one assertion of the negated conclusion and one `(check-sat)`/`(get-model)` in the intended order, regardless of metadata content. Metadata is never concatenated into SMT identifiers or expressions.
- Prefer deterministic sanitization over refusing an otherwise valid obligation. Preserve ordinary names and existing valid script output byte-for-byte where possible.

### 2. Comment-aware SMT fixture and exact promotion

Check in or reuse a file-reading fixture that ignores SMT comment lines before evaluating actual directives, respects the first real `(check-sat)`, and rejects unsupported input. A textual `(check-sat)` inside a comment is not a directive.

- For the malicious name, require complete bound artifact→execution→Amari promotion. After sanitization, the false obligation returns `Some(Sat)`, no certificate, `Some(false)` and remains Emergent. A valid true control returns `Some(Unsat)`, a matching certificate, `Some(true)` and External. `Some(false)` alone is not sufficient because it also admits execution failure.
- Test each malicious property, origin crate and item path independently through direct single and bundle export plus the comment-aware evaluator. Keep Lean's existing CR/LF refusal; do not weaken Lean or manufacture bindings.

### 3. Direction-safe Rust strings and comments

Extend Kani's Rust-string escaping so emitted string literals safely represent every Unicode scalar, including bidi controls U+202A..U+202E and U+2066..U+2069, with escapes such as `\u{202e}`. Keep existing quote/backslash/newline behavior and valid literal content unchanged where possible.

- Apply the same direction/control policy to generated `// property:` comments using a comment-specific single-line sanitizer. Include multiline property, U+007F/C0/C1, U+061C and U+200E/U+200F cases. Ordinary Unicode and semicolons remain readable.
- The original `x\u{202e}` obligation must export and compile under the retained edition-2024 shim, exit 0 without pruning for a true control, and reach `ASSERT_REACHED`. The assertion message decoded by the compiled program must equal the original name bytes, not merely print the marker. Ordinary `law` output remains valid. Do not drop the assertion message or weaken identifier validation.
- Reuse the existing private `kani_shim_2024` in `karpal-verify/tests/kani_soundness.rs` rather than creating an incompatible duplicate. Generated-shim rejection is a named test failure, not a mutant crate compile classification.

## Tests (write first)

Create `karpal-verify/tests/text_injection.rs` with `#![cfg(feature = "std")]` for SMT tests and put Kani shim tests in `karpal-verify/tests/kani_soundness.rs`:

1. `smt_metadata_cannot_inject_directives_or_promote_false` (`#[cfg(all(feature = "std", feature = "amari"))]` for promotion) — exact malicious name, complete bound artifact→execution→Amari result, ordinary true/false controls and matching certificate semantics.
2. `smt_metadata_is_single_line_and_direction_safe` — each malicious property, origin crate and item path independently through direct single/bundle export and comment-aware fixture evaluation; CR/LF/NEL/U+007F/C0/C1/U+2028/U+2029/U+061C/U+200E/U+200F and both bidi ranges cannot create new physical lines or raw controls. Ordinary Unicode and semicolons remain readable, and Lean's existing refusal remains intact.
3. `kani_direction_controls_are_escaped_in_literals_and_comments` — exact R6 name, both bidi ranges, quote/backslash/newline and multiline property. Compiling/running the generated harness with the retained shim exits 0 without pruning, reaches `ASSERT_REACHED`, and decodes the assertion message to the original name bytes. Ordinary `law` control included.
4. `valid_backend_output_is_stable` — existing SMT/Kani golden behavior for ordinary names is unchanged except where a literal escape is required.

Use the file-reading SMT fixture and retained edition-2024 Kani shim, never an external prover. Record RED→GREEN for the exact original counterexamples and valid controls green-before/green-after. Run the focused test both default and `--features amari`.

## File list

- `karpal-verify/src/smt.rs` — inert metadata comment path.
- `karpal-verify/src/kani.rs` — direction-safe Rust strings/comments.
- `karpal-verify/tests/text_injection.rs` — new SMT tests and comment-aware fixture.
- `karpal-verify/tests/kani_soundness.rs` — Kani literal/comment shim tests using the retained private shim.
- Existing SMT/Kani emission/promotion tests only as needed for exact oracles.

No changes to runner/report/receipt internals, invocation authority, API map or CHANGELOG (U36 owns those).

## Mutants (matched controls green)

- `smt_comment_sanitizer_removed` — malicious name/property/origin test fails and the false-promotion witness returns.
- `smt_comment_only_newline_sanitized` — Unicode line/paragraph or direction-control witness fails.
- `smt_property_field_bypassed`, `smt_origin_crate_field_bypassed`, `smt_origin_item_field_bypassed` — each independently sanitized field has a distinguishing direct-export fixture kill.
- `kani_direction_escape_removed` — exact x\u{202e} shim witness fails.
- `kani_comment_sanitizer_removed` — property comment contains raw control/direction text and fails.
- `kani_assertion_message_lost` — decoded assertion message no longer equals the original name and the test fails.
- `rust_string_ordinary_escaping_regressed` — quote/backslash/newline ordinary controls fail.

Compile failures and anchor misses are separate; generated-shim rejection is a named test failure. Any survivor needs a distinguishing witness or equivalence argument.

## Completion gates

Use fresh `target/gates/u32-<attempt>` logs and producer-owned exits with pinned toolchain:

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
12. `cargo test -p karpal-verify --test text_injection` and the same command with `--features amari`.

Implementer runs NO git commands and leaves dirty. Orchestrator performs spec/quality reviews, independent mutations, integrated merge gates and final commit/merge/push.

## Report

For each finding: exact metadata/literal outcome, directive sequence and promotion, comment-aware fixture result, shim/message result, valid-output stability, mutation classifications, all exits/totals, files touched and ambiguities. No external provers.
