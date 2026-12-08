# Plan — karpal-core audit remediation, unit 4: round-3 findings R3-1 (P2), R3-2/R3-3 (P3)

**Unit:** 4 of the `karpal-core` audit-fix ladder · **Depends on:** units 1–3 (`4175993`, `01ffb31`, `121c579`) · **Followed by:** round 4 review (convergence)
**Dispatch class:** Generation (deepseek). **Verify:** orchestrating session re-runs the R3-1 mutation — it MUST fail after this unit.
**Origin:** audit round 3 (`docs/plans/audit-0.10-karpal-core-r3.md`): **NOT CONVERGED** — R3-1 (P2, carryover): a `ResultF::chain` that panics on callback-produced `Err` survives all 335 tests. R3-2, R3-3 are P3 sample-quality fixes.

## Files (test code only — no impl changes)

- `karpal-core/src/chain.rs`
- `karpal-core/src/monad.rs`
- `karpal-core/src/functor.rs`
- `karpal-core/src/extend.rs`

## R3-1 — Result Chain/Monad: callbacks must be able to fail (P2)

**Defect:** every `ResultF` callback in the law tests is `Ok::<_, i32>(…)`. `chain`'s core behavior — propagating an `Err` *produced by the callback* — is never exercised. The orchestrator reproduced the reviewer's mutation: `ResultF::chain` → `match f(a) { Ok(b) => Ok(b), Err(_) => panic!() }` — **335 passed.**

**Fix in `chain.rs`** — replace the body of `result_associativity_law` so `f` and `g` each fail on a generated condition:

```rust
        fn result_associativity_law(
            x in prop::option::of(any::<i32>()).prop_map(|o| o.ok_or(-1)),
            k1 in any::<i32>(),
            k2 in any::<i32>(),
            m1 in any::<i32>(),
            m2 in any::<i32>(),
        ) {
            // f fails when a == m1, g fails when a == m2 — so callback-
            // produced Err flows through BOTH nestings (round-3 R3-1: a
            // chain that panics on callback Err survived the whole suite).
            let f = move |a: i32| if a == m1 { Err(a.wrapping_mul(7)) } else { Ok(a.wrapping_add(k1)) };
            let g = move |a: i32| if a == m2 { Err(a.wrapping_mul(5)) } else { Ok(a.wrapping_mul(k2)) };

            let left = ResultF::<i32>::chain(ResultF::<i32>::chain(x, f), g);
            let right = ResultF::<i32>::chain(x, move |a| ResultF::<i32>::chain(f(a), g));
            prop_assert_eq!(left, right);
        }
```

Add this **deterministic** regression test (plain `#[test]`, ungated, in the same `law_tests` module, outside `proptest!`):

```rust
    #[test]
    fn result_chain_propagates_callback_error() {
        // The exact round-3 probe: input is Ok, the callback fails. The
        // callback's Err MUST surface unchanged.
        let out: Result<i32, i32> = ResultF::<i32>::chain(Ok(3), |_| Err::<i32, i32>(7));
        assert_eq!(out, Err(7));
        // And an input Err must bypass the callback entirely.
        let mut called = false;
        let out: Result<i32, i32> = ResultF::<i32>::chain(Err(1), |_| {
            called = true;
            Ok::<i32, i32>(0)
        });
        assert_eq!(out, Err(1));
        assert!(!called, "callback must not run on an Err input");
    }
```

**Fix in `monad.rs`** — replace the body of `result_left_identity_law` so `f` can fail:

```rust
        fn result_left_identity_law(x in any::<i32>(), k in any::<i32>(), m in any::<i32>()) {
            // f fails exactly at a == m, so left identity must hold for a
            // failing callback as well as a succeeding one.
            let f = move |a: i32| if a == m { Err(a.wrapping_sub(1)) } else { Ok(a.wrapping_add(k)) };
            let left = ResultF::<i32>::chain(ResultF::<i32>::pure(x), f);
            let right = f(x);
            prop_assert_eq!(left, right);
        }
```

## R3-2 — NonEmptyVec Functor composition samples commute (P3)

**Defect:** `f = +k`, `g = −1` are both translations and commute; reversed application order is undetectable in `nonempty_vec_composition_law` (the reviewer reversed `g(f(a))` → `f(g(a))` and only this test of six passed).

**Fix in `functor.rs`** — in `nonempty_vec_composition_law`, change the two function samples to a non-commuting pair:

```rust
            let f = move |a: i32| a.wrapping_mul(k).wrapping_add(1);
            let g = |a: i32| a.wrapping_sub(3);
```

(Do not change any other Functor test — the reviewer confirmed the other five already catch reversal.)

## R3-3 — EnvF Extend callbacks ignore the environment (P3)

**Defect:** both callbacks in `env_associativity_law` read only `w.1`; the environment `w.0` is never consulted, so the test can't observe environment *flow* through nesting. (Preservation itself IS guarded — `comonad::law_tests::env_left_identity_law` catches corruption — so this is sample quality only.)

**Fix in `extend.rs`** — in `env_associativity_law`, make the callbacks environment-sensitive:

```rust
            let f = move |w: &(i32, i32)| w.0.wrapping_add(w.1).wrapping_add(k);
            let g = |w: &(i32, i32)| w.0.wrapping_mul(2).wrapping_sub(w.1);
```

(Both sides still route through `EnvF::<i32>::extend`; the right-hand closure receives the extended pair `(e, g(&(e, a)))` and `f` now reads its `.0` — which is still `e`. This is the correct instantiation; do not alter the assertion.)

## Constraints

- Test code only. No impl, trait, doc, `Cargo.toml` changes. No new deps.
- `#[cfg(any(feature = "std", feature = "alloc"))]` gate retained on the NonEmptyVec test.
- `cargo fmt -p karpal-core` permitted; report it. **No `git` commands of any kind** — including `git stash` for baselines; the orchestrator supplies baselines (clippy 33, missing-doc 79).
- Pipe long tool output through grep/tail; cargo ≤ 600s.

## Completion (filtered)

```bash
cargo test -p karpal-core 2>&1 | grep -E 'test result|FAILED|panicked' | tail -6
cargo clippy -p karpal-core --all-features --all-targets -- -D warnings 2>&1 | grep -cE '^error(\[|:)'
cargo fmt -p karpal-core -- --check && echo FMT-OK
cargo build -p karpal-core --no-default-features 2>&1 | tail -1
```

Expected: all tests pass (335 → 336: one new deterministic test); clippy **33**; FMT-OK; no_std build passes.

## Out of scope

F5–F8 (units 5/6: docs, no_std test configs, CI gates); F9 (Phase 17); every other sampling note — the reviewer's verdicts on the rest were P3-clean.
