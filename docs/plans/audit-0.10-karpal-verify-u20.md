# Plan — karpal-verify unit U20: trust contracts, GPU binders, the oracle's sorts, and missing regression tests (crate 10, R4 fixes for P1 #11; P2 #27, #28, #29, #30, #31)

Unit of `audit-0.10-karpal-verify-plan.md`. Fixes R4 findings 11, 27, 28, 29, 30, 31 (report https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759245180, triage https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759356667) and the docs/CHANGELOG lines they imply. Base: `de5465c` (code identical to `98abe9b`). Runs in parallel with U18 (`lean.rs`, `kani.rs`, `export.rs`), U19 (`obligation.rs` except the error enum) and U23 (`CHANGELOG.md`) on disjoint files.

## Oracle (binding)

1. The reviewer's probe, replayed against **your** HEAD: from a scratch `git worktree add --detach /tmp/u20-scratch <your HEAD>` run `bash /tmp/verify-r4-astra-evidence/probe.sh`. Baseline at `98abe9b` (`/tmp/verify-r4-astra-evidence/results.Ul2aK3/`):
   - `integer-valued le(1,2)=le(2,3) valid=Ok(()) model(x+y)=Ok(true)` — a declared `le : Int × Int → Int` interpreted as addition still goes through the built-in comparison (R4 #28). The probe's `wrong-sort` and `incompatible` lines likewise pass ill-sorted inputs.
   - `gpu name Err(DuplicateDeclaration { name: "aligned_to" })` — `with_buffer_alignment("aligned_to", 16)` declares a variable and a predicate with one name (R4 #29).
   - `identical variable decls=2, Err(DuplicateDeclaration { name: "x" })` — this is the **correct** behaviour (finding 27 is a claim error, not a code error); it must stay.
   - `plain true accepted as associative: true` — `assume_checked` accepts an obligation `Bool(true)` for `IsAssociative<String>`. **This stays `true`** (the function is `unsafe` and cannot check `P, T`); finding 11 is fixed by the contract text and its tests, see §1.
2. The reviewer's independent mutants at your HEAD (`python3 /tmp/verify-r4-astra-evidence/more.py` replays them; copy the four edits below into your own mutation self-check) must **die by test**: `ring_right` (`src/bundle.rs`: in `ring()`'s `right_inverse` call `neg,` → `"other",`), `ring_right_in` (`src/bundle.rs`: in `ring_in()`'s `right_inverse` call `signature.try_unary("neg")?,` → `"other",`), `derive_group` (`karpal-verify-derive/src/lib.rs`: `#identity,\n #inverse,` → `#inverse,\n #identity,`), `backend_variant` (`src/trust.rs`: `_phantom: PhantomData<fn(B) -> B>,` → `_phantom: PhantomData<fn() -> B>,`). Baseline: each passes 269/269 (`/tmp/verify-r4-astra-evidence/more.log`).

After this unit: `integer-valued le(1,2)=le(2,3)` → the model evaluates the law to `Ok(false)` or an `Err(… sort …)` (state which in the report); `wrong-sort`/`incompatible` → `Err`; `gpu name` → `validate()` is `Ok(())` with a binder distinct from `aligned_to`; the four mutants die.

## Operator directives (binding)

- **`assume_checked` cannot check what it cannot see.** `matches_obligation` checks the certificate against the *supplied* obligation; that the supplied obligation states `P` for `T` is the caller's condition. The `# Safety` block says exactly that, and the phrase tests assert it.
- **The oracle honours declarations.** A built-in comparison applies only when the name is undeclared or declared with exactly the predicate signature `Int × Int → Bool`; every value an interpretation produces is checked against the declared sort, and so is every argument.
- **Builders allocate their own binders.** A GPU builder's quantified variable is fresh with respect to every name it declares, whatever label the caller passes.
- Breaking API changes are acceptable and get a `CHANGELOG.md` line. Never weaken an assertion, never disable a test, never add a fixture that skips silently.

## Starting point (read at `98abe9b`; verify each line before relying on it)

- `src/trust.rs:133–144`, `:225–234`, `:246–262`: `assume_checked`'s `# Safety` says "Condition (1) is checked by `matches_obligation` (the digest of the canonical statement)"; the check only compares the certificate's digest with the supplied obligation's digest (R4 #11). `tests/trust_boundary.rs` asserts the phrases (`assume_checked_checks_the_statement_and_requires_the_rest`).
- `src/trust.rs:196–217`: `Certified`'s `PhantomData<fn(B) -> B>` invariance is shown by a doc test that changes `P` only; nothing fails if `B` becomes covariant (R4 #31; `more.py`'s `backend_variant`).
- `tests/common/mod.rs:27–40`, `:62–79`, `:211–229` (U13): `comparison()` is consulted for `le|lt|ge|gt` on two `Int`s regardless of the obligation's declarations; `App` results are not checked against the declared return sort, arguments not against parameter sorts (R4 #28).
- `src/gpu.rs:75–96`: the binder name is derived from the parameter label (`fresh_variables` only guards against other variables), so a label equal to a predicate name collides (R4 #29; R2 #14).
- `src/bundle.rs:466–474`, `:490–498` (`ring`/`ring_in` pass `neg` to both inverse laws), `karpal-verify-derive/src/lib.rs:76–84` (the group bundle call passes identity and inverse); `tests/law_semantics.rs:2020–2038` pins only the **left** negation law's IR (R4 #30).
- `src/obligation.rs:477–501`: `with_decl` interns symbol declarations only; the docs say so; the R4 contract's W3 did not (R4 #27).

## Design (binding)

### 1. `assume_checked`'s safety contract (`trust.rs`, `tests/trust_boundary.rs`)

The `# Safety` block states: `matches_obligation` checks that the certificate was issued for the supplied obligation (digest of its canonical statement); it **cannot** check that the supplied obligation is the canonical statement of `P` for `T` — that remains the caller's condition, exactly as in `assume`; condition (2) (assumptions) is the caller's; condition (3) is not required here and becomes required at `into_proven`. `assume`'s and `into_proven`'s blocks are unchanged. The phrase test for `assume_checked` asserts the new phrases (`cannot check`, `remains the caller`, `into_proven`) and that the old overclaim ("condition (1) is checked") is gone.

### 2. Backend invariance has a regression test (`trust.rs`)

A `compile_fail` doc test on `Certified` that changes **only `B`**: a `Certified<SmtCertificate, P, T>` cannot be assigned to `Certified<&'static SmtCertificate, P, T>` (pick a pair the reviewer's `types.log` shows fails with E0308 and compiles under the covariant mutant — verify both with `cargo test --doc -p karpal-verify` before and after applying `backend_variant`). Keep the existing `P` test.

### 3. The oracle honours declarations (`tests/common/mod.rs`, test-only)

- Built-in comparisons (`le`, `lt`, `ge`, `gt`) apply only when the name is undeclared in the obligation or declared with signature `[Int, Int] → Bool`. A declared `le : Int × Int → Int` is an ordinary interpreted symbol: the per-test `Uninterpreted` closure decides, and its `Int` result is compared as an integer.
- Every value produced by an interpretation is checked against the declared return sort (`Int` vs `Bool`), every argument against the parameter sorts; a mismatch is `Err("… sort …")`, never a coerced comparison.
- Tests in `tests/law_semantics.rs`: `a_declared_integer_valued_le_is_not_a_comparison` (the probe's law evaluates to `Ok(false)` under addition), `ill_sorted_interpretations_are_errors` (`wrong-sort`, `incompatible`), `built_in_comparisons_require_the_predicate_signature`, and the U13 strictness tests keep passing unchanged.

### 4. GPU binders are fresh (`gpu.rs`)

Each builder allocates its quantified variable against the union of every declared name (predicates, symbols, other variables) and the law's own identifiers — the label is metadata, never a binder. `with_buffer_alignment("aligned_to", 16)` validates with a binder such as `x`. Test in `tests/gpu_obligations.rs`: `gpu_binders_never_collide_with_their_predicates` (iterate every builder with its own predicate names as labels: all validate; the binder differs from every declared symbol name).

### 5. Coverage (`tests/law_semantics.rs`, `karpal-verify-derive/tests/export_obligations.rs`)

- `ring_right_inverse_uses_the_negation_symbol` — the complete `canonical()` of `additive_right_inverse` from `ObligationBundle::ring` **and** from `ring_in` against literal expectations (kills `ring_right`, `ring_right_in`).
- `derived_group_passes_identity_and_inverse_in_order` — `#[export_obligations]` on a group struct: the expanded bundle's identity and inverse obligations state the right laws with the right symbols (assert the canonical IR of the identity and inverse rows; kills `derive_group`).
- `duplicate_variable_declarations_remain_an_error` — two identical `Declaration::variable("x", Int)` → `validate()` is `Err(DuplicateDeclaration { name: "x" })`; the `with_decl` docs already say symbol-only; add one sentence to the `with_decl`/`with_symbol` docs in `src/obligation.rs` (**docs only in that file — U19 owns its code**), and the unit's CHANGELOG line narrows the interning claim.

### 6. CHANGELOG

Under `[Unreleased]` → `### Changed (0.10 audit)`: `with_decl`/`with_symbol` intern **symbol** declarations only (duplicate quantified variables remain `DuplicateDeclaration`); GPU builders' binders are allocated independently of the parameter label; `assume_checked`'s documented contract (no API change). The oracle is test-only (no line). **U23 edits the same section in parallel** — keep your lines in ONE contiguous block immediately after the last existing `karpal-verify —` bullet and tell the orchestrator the line range.

## File list

In scope: `karpal-verify/src/trust.rs`, `karpal-verify/src/gpu.rs`, `karpal-verify/src/bundle.rs` (**only** if a test needs a public accessor — otherwise untouched; the mutants target it), `karpal-verify/src/obligation.rs` (**docs only**, the `with_decl`/`with_symbol` doc comments), `karpal-verify/tests/common/mod.rs` (the evaluator), `karpal-verify/tests/{law_semantics,gpu_obligations,trust_boundary}.rs`, `karpal-verify-derive/tests/export_obligations.rs`, `CHANGELOG.md` (your block).

Out of scope: everything else. If a file outside the list breaks, do not edit it — report the file, line and error verbatim.

## Mutants (each must die by test; a compile failure is not a kill)

`assume_checked_overclaims` (the old phrase restored), `backend_variant` (above), `oracle_builtin_overrides_declaration`, `oracle_skips_return_sort`, `oracle_skips_argument_sort`, `gpu_binder_is_label`, `ring_right`, `ring_right_in`, `derive_group`, `interns_variables` (make `with_decl` intern identical variables → the new test must fail).

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u20-<N>`, advanced on every retry)

bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -10; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --no-default-features --features alloc --lib > "$G/test-alloc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-alloc.log" | tail -5; echo "test-alloc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify-derive > "$G/test-derive.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-derive.log" | tail -5; echo "test-derive.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify -p karpal-verify-derive --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; tail -5 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u20-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'

The commit is made only after all nine echoed exit lines read `0`.

## Report

Per finding (11, 27, 28, 29, 30, 31): the tests that pin it and the oracle line that flipped (paste before/after); for the four `more.py` mutants show the killing test; mutation result as test-kills vs compile-kills vs survivors; the nine exit lines with the workspace count; the final SHA and the `ls-remote` confirmation; your CHANGELOG block's line range; any file outside the File list that broke (verbatim).
