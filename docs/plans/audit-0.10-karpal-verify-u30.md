# Plan — karpal-verify unit U30: signature construction and strict oracle evaluation (R5 #20–21)

Unit of `audit-0.10-karpal-verify-r5-fix-round.md`. Independent Wave A work with U28/U29. Base: current `chore/audit-karpal-verify` (code `ad9b993`; later documentation commits are immaterial). Worktree `/home/lucien/worktrees/Karpal/verify-u30`, branch `verify-u30`.

## Oracle (binding)

From `/tmp/verify-r5-astra-evidence/r5.rs` and the fresh orchestrator replay `/tmp/verify-r5-orchestrator-evidence/round5.IqRwB6/main.log`:

- R5 #20 (`probe/u21-r4-adapted.rs:66`, `results.H7Ms40/probe.log:69`): `AlgebraicSignature::monoid(Sort::Int, "op", "op")` makes `ObligationBundle::monoid_in` fail as `InconsistentSymbol { name: "op" }`, while `Obligation::left_identity_in(..., "combine", "identity")` returns `Ok` and only a later `validate()` reports `DuplicateDeclaration { name: "op" }`. The existing fallible direct constructor must return that validation error immediately. After the fix, the bundle stops at that earlier direct error and therefore reports `DuplicateDeclaration`; a genuinely cross-law conflict still reaches `ObligationBundle::interned()` as `InconsistentSymbol`.
- R5 #21: `oracle-missing valid=Ok(()) result=Err("assignment {} unevaluable conclusion (evaluates to None)") visited=["first"]`. The conclusion is `add(first(), second()) = 0`; both constants are declared and the callback returns `None`. The error is correct, but strict evaluation must visit both children: `visited=["first", "second"]`.

After U30, every direct `_in` constructor returns only a validated obligation, and application/arithmetic evaluation visits every child before propagating an unknown or error. The R5 result remains an error; only the missing visitation changes.

## Design (binding)

### 1. Validate direct constructors at their existing fallible boundary

Add a private helper in `obligation.rs`, equivalent to:

```rust
fn into_validated(self) -> Result<Self, ObligationError> {
    self.validate()?;
    Ok(self)
}
```

Route **every** direct `_in` constructor through it after resolving its signature roles. Do not add a public API and do not change `AlgebraicSignature` or `SignatureError`. The complete constructor inventory is:

`associativity_in`, `commutativity_in`, `additive_commutativity_in`, `monoid_identity_in`, `left_identity_in`, `right_identity_in`, `left_inverse_in`, `right_inverse_in`, `left_distributivity_in`, `right_distributivity_in`, `left_annihilator_in`, `right_annihilator_in`, `idempotency_in`, `absorption_in`.

This deliberately uses the existing `validate()` implementation rather than adding a second role-conflict implementation. Duplicate symbol declarations with different arities are errors; repeated identical binary roles (for example lattice `meet = join = "op"` and semiring `add = mul = "op"` in distributivity) remain valid where the existing validator accepts them.

The bundle API is NOT claimed to keep identical error variants or precedence: `monoid_in` now propagates the direct identity constructor's earlier `DuplicateDeclaration` instead of the former later `InconsistentSymbol`. Pin that change explicitly. Also pin a separate cross-law case where direct laws are individually valid and the bundle still returns `InconsistentSymbol`. One existing `law_semantics.rs::signature_lookup_is_fallible` fixture must use a non-reserved identity so it still reaches the intended missing-inverse role check.

### 2. Strict child evaluation in the test oracle

In `tests/common/mod.rs`, change only `eval_term_checked`'s `Term::App` and `Term::Arith` child loops:

1. Evaluate every child into a `Vec<Result<Option<Value>, String>>` without using `?` or returning inside the evaluation loop.
2. After all children have been visited, walk the results in source order. Propagate the first `Err`; collect `Some(Value)`; record any `None`.
3. If any child was `None`, return `Ok(None)` after the complete result walk. Otherwise continue with the existing signature, sort, definition, comparison, interpretation and arithmetic logic unchanged.

This matches `eval_connective`'s existing evaluate-all structure and preserves first-error ordering. Do not alter equality, implication, negation, connectives, domains, models or any production code for #21.

## Tests (write first; watch each fail for the stated reason)

Create `karpal-verify/tests/signature_constructors.rs`:

1. `direct_identity_constructors_reject_conflicting_roles_immediately` — with `AlgebraicSignature::monoid(Sort::Int, "op", "op")`, `left_identity_in`, `right_identity_in` and `monoid_identity_in` all return `Err(ObligationError::DuplicateDeclaration { name: "op" })`. Before the fix they return invalid `Ok` values and the bundle returns `InconsistentSymbol`; after the fix `ObligationBundle::monoid_in` returns the earlier `DuplicateDeclaration`.
2. `direct_group_constructors_reject_conflicting_roles_immediately` — isolate binary/unary collision with `group(Int, "op", "e", "op")` and unary/constant collision with `group(Int, "op", "inv", "inv")`. Both inverse constructors return `DuplicateDeclaration` immediately in each case.
3. `distributivity_interns_identical_binary_roles_but_annihilators_reject_conflicts` — with `AlgebraicSignature::semiring(Sort::Int, "op", "op", "op", "op")`, both distributivity constructors return `Ok`, contain ONE interned binary symbol and validate successfully. Both annihilator constructors return `DuplicateDeclaration` immediately because binary `mul` and constant `zero` conflict.
4. `cross_law_conflicts_remain_bundle_inconsistent_symbol_errors` — use `semiring(Int, add="op", mul="mul", zero="zero", one="op")`. Every constituent obligation is individually valid: add/zero and mul/one do not conflict within any law. The add/one collision appears only across laws, so `ObligationBundle::semiring_in` reaches `InconsistentSymbol { name: "op" }` at interning.
5. `all_direct_in_constructors_return_valid_obligations` — invoke all 14 constructors with valid semigroup/monoid/group/semiring/ring/lattice signatures as appropriate. Assert each returns `Ok` and its value's `validate()` is `Ok(())`. Include repeated-identical-binary lattice and distributivity controls.
6. `all_direct_in_constructors_reject_an_empty_obligation_name` — call EVERY constructor in the 14-item inventory with otherwise valid roles and obligation name `""`. Every call returns `Err(ObligationError::EmptyName)` immediately; unchanged code returns `Ok`, so this is the distinguishing bypass witness for every constructor.
7. `missing_roles_keep_their_signature_errors` — missing binary, unary and constant roles still return `ObligationError::MissingRole { role }`. In `tests/law_semantics.rs::signature_lookup_is_fallible`, change the monoid identity from reserved `"0"` to valid `"zero"` so `group_in` still reaches `MissingRole { role: "inverse" }`; retain the existing separate reserved-name regression unchanged.

Create `karpal-verify/tests/strict_evaluation.rs` (import the same `tests/common` helpers used by `law_semantics.rs`; do not use `eval_term`, which flattens errors):

8. `arithmetic_evaluates_every_child_before_returning_unknown` — exact R5 `add(first(), second()) = 0`. `law_holds` returns `Err("assignment {} unevaluable conclusion (evaluates to None)")` and the log is exactly `["first", "second"]`.
9. `application_evaluates_arguments_but_not_parent_after_unknown` — declare two-Int-argument opaque `f` and conclusion `f(first(), second()) = 0`. With both arguments unknown, the error is unevaluable and the log is exactly `["first", "second"]`, explicitly WITHOUT `f`. Add an all-known control returning `Value::Int(0)` for every symbol: `law_holds` is `Ok(true)` and the log is `["first", "second", "f"]`.
10. `application_and_arithmetic_errors_keep_source_order_after_full_evaluation` — for EACH shape, declare Int constants `first` and `second` whose callbacks both return `Some(Value::Bool(false))`. Require both visits and the exact first error ``sort mismatch in interpretation of `first`: expected Int, found Bool``; the parent `f` is not called in the application case.
11. `a_later_error_precedes_an_earlier_unknown_after_full_evaluation` — for EACH shape, `first` returns `None` and `second` returns `Some(Value::Bool(false))`. Require both visits and the exact later error ``sort mismatch in interpretation of `second`: expected Int, found Bool``; unchanged code returns unknown before visiting `second`.
12. `known_unknown_positions_and_middle_of_three_arguments_are_total` — cover known→unknown, unknown→known and a three-argument application with a known first, unknown middle and known/error third. Assert every argument is visited in source order and the specified error/unknown result follows the two-pass rule, with the parent called only when every argument is known and no error occurred.

## File list

In scope:

- `karpal-verify/src/obligation.rs` — private `into_validated` helper and the 14 constructor returns only.
- `karpal-verify/tests/common/mod.rs` — only the `Term::App` and `Term::Arith` evaluation loops.
- `karpal-verify/tests/signature_constructors.rs` — new.
- `karpal-verify/tests/strict_evaluation.rs` — new.
- `karpal-verify/tests/law_semantics.rs` — ONLY the `signature_lookup_is_fallible` monoid identity fixture `"0"` → `"zero"`, preserving its intended missing-inverse check.

Out of scope: `signature.rs`, `bundle.rs`, all other production files, CHANGELOG and API-map documents (U31 owns final documentation). If another file fails, report rather than editing it.

## Mutants (matched controls green; named test failure required)

- `one_constructor_bypasses_helper` — apply once to EACH of the 14 constructors; empty-name test 6 kills every bypass. Test 5 and test 3's distributivity assertions are matched controls, not claimed RED cases.
- `direct_identity_validation_removed` — identity test 1 fails; it does not implicate inverse constructors.
- `direct_group_validation_removed` — isolated group test 2 fails.
- `direct_semiring_validation_removed` — annihilator assertions in test 3 fail while valid distributivity controls stay green.
- `bundle_conflict_misclassified` — test 4 distinguishes direct validity from bundle `InconsistentSymbol`.
- `app_returns_on_first_unknown` / `arith_returns_on_first_unknown` — tests 8–9 and 11–12 fail for the corresponding loop.
- `app_returns_on_first_error` / `arith_returns_on_first_error` — test 10 fails for the corresponding loop because the FIRST child errors and the second must still be visited. Test 11's final-child error does not distinguish this mutant.
- `app_errors_reordered` / `arith_errors_reordered` — test 10 detects the changed first error without losing full visitation.
- `unknown_precedes_error` — test 11 fails when the later error is swallowed by the earlier unknown.
- `parent_called_with_unknown_argument` — test 9 kills it explicitly.

Compile failures and anchor misses are separate classifications, not test-kills.

## Completion gates

Use fresh `target/gates/u30-<attempt>` labels, advancing `<attempt>` on every retry. Each command is one self-contained call; the displayed filter reads the log, never the producer's status.

bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -10; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --no-default-features --features alloc --lib > "$G/test-alloc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-alloc.log" | tail -5; echo "test-alloc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; tail -5 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u30-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo build --no-default-features -p karpal-verify > "$G/build-nodef.log" 2>&1; rc=$?; tail -5 "$G/build-nodef.log"; echo "build-nodef.log exit=$rc"; exit $rc'

Every regression test must show RED for the stated reason before implementation, then GREEN. Valid-role and missing-role controls are green-before/green-after checks, not artificial RED cases; within test 3, only distributivity is a control — the annihilator assertions are RED-before regressions. All nine gate exit lines must be zero. The implementer moment runs NO git commands and leaves changes dirty. The orchestrator independently reviews the diff, replays R5 #20–21, runs the mutation inventory and repeats the integrated merge gates before committing and merging `--no-ff`.

## Report

Per finding: failing-before/passing-after test names and exact oracle lines; all 14 constructor routes confirmed by empty-name and valid controls; direct versus bundle error variants; application/arithmetic visitation and error traces; mutation classifications; nine exit lines and test totals; files touched; ambiguities resolved. The orchestrator alone records the final SHA and handles commit/merge. No external provers are run.
