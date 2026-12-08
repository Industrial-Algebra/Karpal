# Plan — karpal-core audit remediation, unit 2: law-test matrix for untested instances (F4)

**Unit:** 2 of the `karpal-core` audit-fix ladder · **Depends on:** unit 1 (committed `4175993`) · **Followed by:** unit 3 (F5/F7 docs), unit 4 (F6/F8 gates)
**Dispatch class:** Generation (deepseek). **Verify:** orchestrating session audits each test for vacuity.
**Origin:** audit F4 (P2): law tests cover only `OptionF`/`ResultF`/`VecF`; `IdentityF`, `NonEmptyVecF`, `EnvF` have **no** law properties across Functor/Apply/Applicative/Chain/Monad/Extend/Comonad; `VecF` is missing Applicative interchange and Plus annihilation.

## Goal

Close the per-instance coverage gaps named below by **extending each file's existing `law_tests` module** with property tests in the file's established `proptest! { ... }` pattern. Every new test must call the **actual trait method** under audit (`Functor::fmap`, `Applicative::ap`, `Chain::chain`, …) — never a substitute operation. Where a value is a function, use nontrivial samples (not `id`, not constant) so both sides of an equation can disagree.

## Files (test code only — no impl changes)

- `karpal-core/src/functor.rs`
- `karpal-core/src/apply.rs`
- `karpal-core/src/applicative.rs`
- `karpal-core/src/chain.rs`
- `karpal-core/src/monad.rs`
- `karpal-core/src/extend.rs`
- `karpal-core/src/comonad.rs`
- `karpal-core/src/plus.rs`

Do NOT modify any impl block, trait, or doc comment. If a test cannot be written without changing an impl, STOP and report it — do not change the impl.

## Instance facts (verified — rely on these)

- `IdentityF::Of<T> = T`. A value of `IdentityF<i32>` is just an `i32`. Methods are called as `IdentityF::fmap(x, f)`, `IdentityF::pure(a)`, `IdentityF::ap(ff, fa)`, `IdentityF::chain(x, f)`.
- `NonEmptyVec<T>` has `NonEmptyVec::singleton(v)` and `NonEmptyVec::new(head, tail)`, is `Clone`. `NonEmptyVecF::Of<T> = NonEmptyVec<T>`.
- `EnvF<E>::Of<T> = (E, T)`. A value of `EnvF<i32>` applied to `i32` is `(i32, i32)`. Comonad methods: `EnvF::<E>::extract(&(e, a)) == a`; `EnvF::<E>::extend(w, f)` where `f: Fn(&EnvF<E>::Of<A>) -> B`. Read `comonad.rs` lines 60–90 and `extend.rs` lines 100–150 FIRST and mirror the exact call forms already used for `EnvF`/`NonEmptyVecF` there.
- Every file already imports `use proptest::prelude::*;` inside `law_tests`. Use `any::<i32>()` for element values; `prop::collection::vec(any::<i32>(), 0..6)` for Vec tails.
- Function-valued arguments must be **closures over generated ints** (e.g. `let k = ...; let f = move |a: i32| a.wrapping_mul(k).wrapping_add(1);`). Do not use `|a| a` or `|a| 0` as the *only* function sample in a law — those can make a wrong impl pass.

## Tests (complete list — every test named, every assertion enumerated)

### functor.rs → extend `mod law_tests`
Inside `proptest!`:
- `identity_identity_law(x in any::<i32>())`: `IdentityF::fmap(x, |a| a) == x`.
- `identity_composition_law(x in any::<i32>(), k in any::<i32>())`: with `f = |a| a.wrapping_add(k)`, `g = |a| a.wrapping_mul(2)`: `IdentityF::fmap(x, move |a| g(f(a))) == IdentityF::fmap(IdentityF::fmap(x, f), g)`.
- `nonempty_vec_identity_law(head in any::<i32>(), tail in prop::collection::vec(any::<i32>(), 0..5))`: let `x = NonEmptyVec::new(head, tail)`; `NonEmptyVecF::fmap(x.clone(), |a| a) == x`.
- `nonempty_vec_composition_law(head, tail, k)` (same generators): `fmap(x, g∘f) == fmap(fmap(x, f), g)` with `f = |a| a.wrapping_add(k)`, `g = |a| a.wrapping_sub(1)`.
- `env_identity_law(e in any::<i32>(), a in any::<i32>())`: `x = (e, a)`; `EnvF::<i32>::fmap(x.clone(), |v| v) == x`. (Mirror the exact `EnvF::<E>::fmap` call form from the existing impl.)
- `env_composition_law(e, a, k)` (same generators): composition law on `(e, a)` with the same `f`/`g` shape.

### apply.rs → extend `mod law_tests`
Inside `proptest!`:
- `identity_composition_law(x in any::<i32>(), k in any::<i32>())`: Apply composition: `ap(ap(fmap(ff, |g| move |b| g(b)), ???)` — **use the exact composition law statement already written in `apply.rs`'s trait doc (lines ~14–15) and already tested for OptionF in `option_composition` (lines ~153–165)**; instantiate it for `IdentityF` with nontrivial function samples. Both sides must be computed through `IdentityF::ap` and `IdentityF::fmap`.
- `result_composition_law(...)`: the same law for `ResultF<i32, i32>` over both `Ok` and `Err` branches — generate `x in prop::option::of(any::<i32>()).prop_map(|o| o.ok_or(-1))` or equivalent so both branches occur; assert with `prop_assert_eq!`.
- `nonempty_vec_composition_law(head, tail, k)`: same law for `NonEmptyVecF`.

### applicative.rs → extend `mod law_tests`
Inside `proptest!`:
- `vec_interchange_law(y in any::<i32>(), k in any::<i32>())`: `u = VecF::pure(move |b: i32| b.wrapping_add(k))` (a Vec of one function); `v = VecF::pure(y)`. Interchange: `ap(u, VecF::pure(y)) == ap(VecF::pure(move |f: fn(i32)->i32| ???))` — **use the exact interchange law statement in the trait doc (lines ~14–17) and the existing `option_interchange` test (line ~99) as the pattern**; instantiate for `VecF`. If the law requires wrapping a function-value in `pure`, do that; both sides via `VecF::ap`/`VecF::pure`.
- `identity_identity_law(x in any::<i32>())`: `ap(pure(|a| a), pure(x)) == pure(x)` via `IdentityF`.
- `identity_homomorphism_law(x in any::<i32>(), k in any::<i32>())`: `ap(pure(f), pure(x)) == pure(f(x))` via `IdentityF`, `f = |a| a.wrapping_add(k)`.
- `identity_interchange_law(y in any::<i32>(), k in any::<i32>())`: interchange via `IdentityF` mirroring `option_interchange`.
- `result_identity_law`, `result_homomorphism_law`: the identity and homomorphism laws for `ResultF` over both branches (same generator trick as apply.rs).

### chain.rs → extend `mod law_tests`
Inside `proptest!`:
- `identity_associativity_law(x in any::<i32>(), k1 in any::<i32>(), k2 in any::<i32>())`: `f = |a| a.wrapping_add(k1)`, `g = |a| a.wrapping_mul(k2)` (as `IdentityF::Of<_>` values): `chain(chain(x, f), g) == chain(x, move |a| chain(f(a), g))`.
- `result_associativity_law(x: Result<i32,i32> over both branches, k1, k2)`: same for `ResultF` — both branches.
- `nonempty_vec_associativity_law(head, tail, k1, k2)`: same for `NonEmptyVecF` (functions return singletons).

### monad.rs → extend `mod law_tests`
Inside `proptest!`:
- `identity_left_identity_law(x in any::<i32>(), k in any::<i32>())`: `chain(IdentityF::pure(x), f) == f(x)`, `f = |a| a.wrapping_add(k)`.
- `identity_right_identity_law(x in any::<i32>())`: `chain(x, IdentityF::pure) == x`.
- `result_left_identity_law(x in any::<i32>(), k in any::<i32>())`: left identity for `ResultF` (pure of `i32`).
- `result_right_identity_law(x: Result<i32,i32> both branches)`: right identity for `ResultF`.
- `nonempty_vec_left_identity_law(x in any::<i32>(), k in any::<i32>())`: left identity for `NonEmptyVecF` (`f = |a| NonEmptyVec::singleton(a.wrapping_add(k))`).
- `nonempty_vec_right_identity_law(head, tail)`: right identity for `NonEmptyVecF`.

### extend.rs → extend `mod law_tests`
Inside `proptest!`:
- `identity_associativity_law(x in any::<i32>(), k in any::<i32>())`: Extend associativity via `IdentityF::extend` — **state the law exactly as the trait doc (lines ~15–16) gives it, in the value-first order the Rust signature uses**; use `f = |w: &i32| w.wrapping_add(k)`, `g = |w: &i32| w.wrapping_mul(2)`.
- `env_associativity_law(e in any::<i32>(), a in any::<i32>(), k in any::<i32>())`: Extend associativity for `EnvF<i32>` on `(e, a)` — mirror the call forms from `extend.rs`'s existing NonEmptyVec test (lines ~155–171) and `comonad.rs`'s EnvF tests (lines ~120–133).

### comonad.rs → extend `mod law_tests`
Inside `proptest!`:
- `identity_left_identity_law(x in any::<i32>(), k in any::<i32>())`: `extend(x, extract) == x` for `IdentityF`.
- `identity_right_identity_law(x, k)`: `extract(extend(x, f)) == f(&x)` for `IdentityF`, `f = |w: &i32| w.wrapping_add(k)`.
- `env_left_identity_law(e in any::<i32>(), a in any::<i32>())`: `extend(w, extract) == w` for `w = (e, a)` — mirror `comonad.rs` line ~132's call form.
- `env_right_identity_law(e, a, k)`: `extract(extend(w, f)) == f(&w)` for `EnvF`, `f = |w: &(i32,i32)| w.1.wrapping_add(k)`.

### plus.rs → extend `mod law_tests`
Inside `proptest!`:
- `vec_annihilation_law(x in prop::collection::vec(any::<i32>(), 0..5), k in any::<i32>())`: Plus annihilation — **use the exact statement from the trait doc (lines ~13–16)**: `fmap(zero(), f) == zero()` and/or `fmap(fa, |_| ...)` as the doc states; instantiate for `VecF` with `f = |a| a.wrapping_add(k)`. Both sides via `VecF::empty`/`VecF::fmap`.

## Red-before-green (vacuity check, part of the contract)

For each file, after adding its tests, run them. They should **all pass** against the current impls (the audit found the impls correct for these instances; only coverage was missing). If any **fails**, that is a real finding — do NOT weaken the test. Report the failing law with its inputs. The orchestrating session will triage it as a new audit finding.

## Constraints

- Test code only. No impl, trait, doc, or `Cargo.toml` changes. No new deps.
- Use each file's existing `proptest!` block — append `#[test] fn` entries inside it. Do not create a second `proptest!` block.
- Keep `#[cfg(...)]` gates consistent with the instance: `NonEmptyVecF`/`VecF` tests must sit under the same `#[cfg(any(feature = "std", feature = "alloc"))]` gate the instance uses (check how the file's existing Vec tests are gated, if at all, and match it). `IdentityF`/`EnvF` tests are ungated.
- Do NOT run `cargo fmt` on the workspace. `cargo fmt -p karpal-core` is permitted; report it.
- No `git` commands of any kind.

## Completion (filtered)

```bash
cargo test -p karpal-core 2>&1 | grep -E 'test result|FAILED|panicked' | tail -15
cargo test -p karpal-core --no-default-features 2>&1 | grep -c '^error'
cargo build -p karpal-core --no-default-features 2>&1 | tail -1
cargo clippy -p karpal-core --all-features --all-targets -- -D warnings 2>&1 | grep -E '^error' | grep -v 'adjunction.rs:1(144|243)' | wc -l
cargo fmt -p karpal-core -- --check && echo FMT-OK
```

Expected: all tests pass; `--no-default-features` error count **not increased** vs. before your edits (189 pre-existing — F6, fenced); clippy: zero errors outside the two pre-existing `adjunction.rs` ones; FMT-OK.

## Out of scope

- F1–F3 (fixed, unit 1), F5 (law docs), F6 (no_std test configs), F7 (crate docs), F8 (CI gates), F9 (bundles), F10 (Foldable — deliberately: the audit classified it definitional-by-design; noncommutative supplements are a separate P3 unit).
- `Alt`/`Alternative`/`Invariant`/`Foldable`/`Traversable` gaps (separate unit — this one is the Functor→Monad stack + Extend/Comonad + Plus).
