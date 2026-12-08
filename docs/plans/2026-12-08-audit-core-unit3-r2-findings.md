# Plan — karpal-core audit remediation, unit 3: round-2 findings R2-1 … R2-5

**Unit:** 3 of the `karpal-core` audit-fix ladder · **Depends on:** units 1–2 (`4175993`, `01ffb31`) · **Followed by:** round 3 review
**Dispatch class:** Generation (deepseek). **Verify:** orchestrating session re-runs the reviewer's mutation (R2-1) — it MUST fail after this unit.
**Origin:** audit round 2 (`docs/plans/audit-0.10-karpal-core-r2.md` output): four P2 remediation findings, one P3.

## Files

- `karpal-core/src/chain.rs` (test code only)
- `karpal-core/src/monad.rs` (test code only)
- `karpal-core/src/apply.rs` (test helper + test code only)
- `karpal-core/src/selective.rs` (**doc comment only** — do not touch impl or test)
- `karpal-core/src/semigroup.rs` (**doc comment only** on `impl_additive_semigroup_approx!`)

No impl changes anywhere. No other files.

## R2-1 — NonEmptyVec Chain/Monad tests must exercise returned tails (P2)

**Defect:** every `NonEmptyVecF` callback in the new Chain/Monad tests returns `singleton`, so `chain`'s tail-concatenation (`tail.extend(result.tail)`) is never exercised. The reviewer mutated the impl to discard returned tails and **all 333 tests passed**.

**Fix — replace the singleton callbacks with callbacks that return generated nonempty tails:**

In `chain.rs`, replace the body of `nonempty_vec_associativity_law` so the generators gain a tail-length and the callbacks build `NonEmptyVec::new(head, vec![...])`:

```rust
        fn nonempty_vec_associativity_law(
            head in any::<i32>(),
            tail in prop::collection::vec(any::<i32>(), 0..5),
            k1 in any::<i32>(),
            k2 in any::<i32>(),
            n1 in 1usize..4,
            n2 in 1usize..4,
        ) {
            let x = NonEmptyVec::new(head, tail);
            // Callbacks return a head PLUS a nonempty tail of length n, so
            // `chain` must concatenate returned tails (the round-2 mutation
            // discarded them and every test still passed).
            let f = move |a: i32| {
                let t = (0..n1).map(|i| a.wrapping_add(k1).wrapping_add(i as i32)).collect();
                NonEmptyVec::new(a.wrapping_add(k1), t)
            };
            let g = move |a: i32| {
                let t = (0..n2).map(|i| a.wrapping_mul(k2).wrapping_sub(i as i32)).collect();
                NonEmptyVec::new(a.wrapping_mul(k2), t)
            };

            let left = NonEmptyVecF::chain(NonEmptyVecF::chain(x.clone(), f), g);
            let right = NonEmptyVecF::chain(x, move |a| NonEmptyVecF::chain(f(a), g));
            prop_assert_eq!(left, right);
        }
```

In `monad.rs`, replace `nonempty_vec_left_identity_law`'s body:

```rust
        fn nonempty_vec_left_identity_law(x in any::<i32>(), k in any::<i32>(), n in 1usize..4) {
            // f returns a nonempty tail: left identity must preserve it whole.
            let f = move |a: i32| {
                let t = (0..n).map(|i| a.wrapping_add(k).wrapping_mul(i as i32 + 1)).collect();
                NonEmptyVec::new(a.wrapping_add(k), t)
            };
            let left = NonEmptyVecF::chain(NonEmptyVecF::pure(x), f);
            let right = f(x);
            prop_assert_eq!(left, right);
        }
```

Also add **one** new test in `chain.rs` (inside `proptest!`, under the same `#[cfg(any(feature = "std", feature = "alloc"))]` gate) that pins the exact probe the reviewer used:

```rust
        #[test]
        fn nonempty_vec_chain_concatenates_returned_tails() {
            // Exact round-2 probe: a singleton input whose callback returns a
            // tail. The tail MUST survive.
            let out = NonEmptyVecF::chain(NonEmptyVec::singleton(1), |a| NonEmptyVec::new(a, vec![2]));
            prop_assert_eq!(out.head, 1);
            prop_assert_eq!(out.tail, vec![2]);
        }
```

(If `prop_assert_eq!` is rejected outside a `proptest!` arg-binding context, write it as a plain `#[test] fn` with `assert_eq!` outside the `proptest!!` block, gated identically. Report which.)

## R2-3 — `pick_fn` successor selection collides at integer wraparound (P2)

**Defect:** `pick_fn(k.wrapping_add(1))` equals `pick_fn(k)` when `k == i32::MAX` (both reduce to `1 mod 3`). One generated case in ~4·10⁹ — but it is a true `f == g` sample.

**Fix in `apply.rs`** — change the helper to take the branch index directly and select the successor in the *reduced* domain. Replace the existing `pick_fn` with:

```rust
    /// Three distinct affine functions, selected by a reduced index in
    /// `0..3`. Successor selection must happen AFTER reduction: at
    /// `k == i32::MAX`, `k.wrapping_add(1)` reduces to the same branch as
    /// `k` (round-2 R2-3), yielding `f == g`.
    fn pick_fn(idx: u8) -> fn(i32) -> i32 {
        match idx % 3 {
            0 => |a| a.wrapping_add(1),
            1 => |a| a.wrapping_mul(3).wrapping_sub(2),
            _ => |a| a.wrapping_sub(7),
        }
    }
```

Update every call site in `apply.rs`'s tests (lines ~200–245) from `pick_fn(k)` / `pick_fn(k.wrapping_add(1))` to:

```rust
            let idx = (k.rem_euclid(3)) as u8;
            let f = pick_fn(idx);
            let g = pick_fn((idx + 1) % 3);
```

Add one plain test in `apply.rs`'s test module pinning the boundary:

```rust
    #[test]
    fn pick_fn_successor_is_distinct_at_i32_max() {
        // The round-2 counterexample: MAX and MAX.wrapping_add(1) share a branch.
        let idx = (i32::MAX.rem_euclid(3)) as u8;
        let f = pick_fn(idx);
        let g = pick_fn((idx + 1) % 3);
        assert_ne!(f(0), g(0), "successor must be a different function at the wraparound boundary");
    }
```

## R2-2 — Selective's documented identity is inverted (P2)

**Defect:** the unit-1 doc rewrite says `Right = Ok`, identity `select(fmap(x, Ok), f) == x`. The implementation applies `f` on `Ok` and resolves `Err` directly. So `select(fmap(Some(3), Ok), f) == Some(f(3)) == Some(4)`, NOT `Some(3)`. The doc is false for `Some`; true for `None`.

**Fix in `selective.rs`** — replace the `/// # Laws` doc block (lines ~9–20) verbatim with:

```rust
/// # Laws
///
/// This API's encoding: `Ok(a)` *requests application* of the handler;
/// `Err(b)` *already holds the resolved value* and bypasses it. So with
/// `x : Option<A>` and `f : Fn(A) -> B`:
///
/// - **Identity (resolved):** `select(fmap(x, Err), f) == x` — wrapping
///   every value in `Err` means every value is already resolved, so `f`
///   is never applied. (For `x = Some(3)`, `select(fmap(x, Err), f) == Some(3)`.)
/// - **Application:** `select(fmap(x, Ok), f) == fmap(x, f)` — wrapping in
///   `Ok` applies `f` to every present value; for `x = None` both sides
///   are `None`.
/// - **Associativity, distributivity:** required for a lawful Selective
///   (Mokhov et al., *Applicative selective functors*); **not yet witnessed
///   by property tests** — see the audit law inventory for the worklist.
```

Do NOT change the implementation or the existing `option_identity` test (which correctly uses `Err`).

## R2-4 — Signed-zero hedge is false under `==` (P2)

**Defect:** the float caveat says the identity law "`0.0 + x == x` holds for all finite `x`; fails for `-0.0` versus `0.0` only in sign." Under Rust's `==`, `-0.0 == 0.0` is `true`, so `0.0 + (-0.0) == -0.0` **holds**. The hedge states a falsehood.

**Fix in `semigroup.rs`** — in the `impl_additive_semigroup_approx!` doc block, replace the last two sentences (from "The identity law" to the end of that paragraph) verbatim with:

```rust
/// The identity law holds for every finite `x` under `==`, signed zero
/// included (`0.0 + (-0.0) == -0.0` is `true`). Addition does not preserve
/// negative zero's *sign bit* (`0.0 + (-0.0)` is `+0.0`), which matters only
/// for bit-level comparison, not for equality.
```

## R2-5 — Correct the test count (P3, reporting)

No code change. When you report, state the **exact** number of `fn *_law` tests added by this unit and the new total. The orchestrator will correct the record (unit 2 added 31 law tests + 2 helpers, not 33).

## Constraints

- Test code + the two doc blocks only. No impl changes. No new deps. No `Cargo.toml` changes.
- Every `NonEmptyVecF`/`VecF` test carries `#[cfg(any(feature = "std", feature = "alloc"))]`, matching the instance gate.
- `cargo fmt -p karpal-core` permitted; report it. No `git` commands of any kind.
- Pipe long tool output through grep/tail; cargo ≤ 600s.

## Completion (filtered)

```bash
cargo test -p karpal-core 2>&1 | grep -E 'test result|FAILED|panicked' | tail -8
cargo clippy -p karpal-core --all-features --all-targets -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
cargo fmt -p karpal-core -- --check && echo FMT-OK
cargo doc -p karpal-core --no-deps 2>&1 | grep -E 'warning.*(selective|semigroup|unresolved)' | wc -l
```

Expected: all tests pass; clippy count **33** (unchanged — all pre-existing); FMT-OK; zero new doc warnings.

## Out of scope

F5–F10 (deferred units); the sampling weaknesses the reviewer noted but did not flag as P2 (translations-only in Functor composition; callback-generated `Err` in Result Chain tests; environment-insensitive EnvF callbacks) — these are **recorded for the law-matrix follow-up unit**, not this one.
