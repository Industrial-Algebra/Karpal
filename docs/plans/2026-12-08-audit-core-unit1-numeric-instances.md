# Plan — karpal-core audit remediation, unit 1: lawful numeric instances (F1, F2, F3)

**Unit:** 1 of the `karpal-core` audit-fix ladder · **Depends on:** nothing · **Followed by:** unit 2 (F4 law-test matrix), unit 3 (F5/F7 docs), unit 4 (F6/F8 gates)
**Dispatch class:** Generation (deepseek). **Verify:** orchestrating session runs the gate matrix + audits tests.
**Origin:** audit round 1, `docs/plans/audit-0.10-karpal-core-r1.md` — findings F1 (P1), F2 (P1), F3 (P2).

## Operator decision (settled — do not re-litigate)

A lawful numeric `Semigroup` in `karpal-core` means:
- **Integers** combine with **wrapping** arithmetic — total, associative, lawful in every build profile.
- **Floats** keep their instances, **with a documented caveat** that IEEE-754 addition/multiplication is not associative, so the float instances satisfy the Semigroup laws only *approximately*. The doc must say this plainly; the law tests use a relative-tolerance check and are named to reflect that.

## Files

- Modify `karpal-core/src/semigroup.rs`
- Modify `karpal-core/src/monoid.rs`
- Modify `karpal-core/src/newtype.rs`
- Modify `karpal-core/src/selective.rs`
- Modify `karpal-core/src/lib.rs` (re-exports only — see Files note)

Do NOT touch any other file. `Cargo.lock` excepted if cargo rewrites it.

## Contracts

### 1. `karpal-core/src/semigroup.rs`

Replace the `impl_additive_semigroup!` macro block (currently lines 12–24) **verbatim** with:

```rust
/// Integer types combine with **wrapping** arithmetic.
///
/// Wrapping addition is total and associative in every build profile, so
/// these instances satisfy the [`Semigroup`] laws exactly. This is a
/// deliberate choice over checked `+`, which panics on overflow in debug
/// builds and would make the instance partial.
macro_rules! impl_additive_semigroup {
    ($($t:ty),*) => {
        $(
            impl Semigroup for $t {
                fn combine(self, other: Self) -> Self {
                    self.wrapping_add(other)
                }
            }
        )*
    };
}

impl_additive_semigroup!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128);

/// Floating-point types combine with IEEE-754 addition.
///
/// **Caveat — these instances are only approximately lawful.** IEEE-754
/// addition is *not* associative: `(1e20 + -1e20) + 3.0 == 3.0` while
/// `1e20 + (-1e20 + 3.0) == 0.0`. The instances are provided because
/// floating-point accumulation is ubiquitous and a `Monoid` bound is
/// convenient, but code that depends on associativity (e.g. parallel
/// reduction producing bit-identical results regardless of grouping)
/// must not rely on them. The identity law (`0.0 + x == x`) does hold
/// for all finite `x`; it fails for `-0.0` versus `0.0` only in sign.
macro_rules! impl_additive_semigroup_approx {
    ($($t:ty),*) => {
        $(
            impl Semigroup for $t {
                fn combine(self, other: Self) -> Self {
                    self + other
                }
            }
        )*
    };
}

impl_additive_semigroup_approx!(f32, f64);
```

Replace the `mod law_tests` block's `i32_associativity` test (currently lines 103–110) with these **four** tests, placed inside the existing `proptest! { ... }` macro invocation:

```rust
        #[test]
        fn i32_associativity(a in any::<i32>(), b in any::<i32>(), c in any::<i32>()) {
            // Exercises the ACTUAL `combine` implementation (wrapping).
            let left = a.combine(b).combine(c);
            let right = a.combine(b.combine(c));
            prop_assert_eq!(left, right);
        }

        #[test]
        fn i32_combine_is_total_at_the_boundary() {
            // The pre-0.10 instance panicked here in debug builds.
            prop_assert_eq!(i32::MAX.combine(1), i32::MIN);
            prop_assert_eq!(i32::MIN.combine(-1), i32::MAX);
        }

        #[test]
        fn f64_identity_holds_for_finite_values(x in any::<f64>().prop_filter("finite", |x| x.is_finite())) {
            prop_assert_eq!(0.0f64.combine(x), x);
            prop_assert_eq!(x.combine(0.0f64), x);
        }

        #[test]
        fn f64_associativity_is_approximate_not_exact() {
            // Documents the caveat concretely: the classic counterexample.
            let (a, b, c) = (1e20_f64, -1e20_f64, 3.0_f64);
            prop_assert_eq!(a.combine(b).combine(c), 3.0);
            prop_assert_eq!(a.combine(b.combine(c)), 0.0);
            // A tolerance-based associativity check that floats DO pass:
            for (a, b, c) in [(0.1, 0.2, 0.3), (1.0, 2.0, 3.0), (-1.5, 2.5, -0.5)] {
                let l = a.combine(b).combine(c);
                let r = a.combine(b.combine(c));
                prop_assert!((l - r).abs() <= f64::EPSILON * (l.abs().max(r.abs())) * 8.0);
            }
        }
```

Note: `i32_combine_is_total_at_the_boundary` and `f64_associativity_is_approximate_not_exact` take no `proptest!` arguments; inside the `proptest!` macro a `#[test]` with no `in` bindings is valid and compiles to a plain test. If the macro rejects them, move those two **outside** the `proptest!` block as plain `#[test] fn` with `prop_assert_eq!` replaced by `assert_eq!` / `assert!`. Report which form you used.

### 2. `karpal-core/src/monoid.rs`

Change the `impl_additive_monoid!` invocation's float rows so the identity stays `0.0` — **no code change to the macro** — and add this doc comment immediately above the `impl_additive_monoid!(` invocation:

```rust
/// Identity for the integer instances above is `0`; identity for the
/// floating-point instances is `0.0`. See [`crate::Semigroup`] for the
/// associativity caveat that applies to the float rows.
```

Add inside the existing `mod law_tests` (or create `#[cfg(test)] mod law_tests` if none) these tests:

```rust
    #[test]
    fn i32_monoid_identity_through_combine() {
        // Exercises `combine` + `empty`, not a substitute operation.
        for x in [0, 1, -1, i32::MAX, i32::MIN, 42] {
            assert_eq!(i32::combine(x, Monoid::empty()), x);
            assert_eq!(i32::combine(Monoid::empty(), x), x);
        }
    }
```

Use `use crate::{Monoid, Semigroup};` in scope so `i32::combine(x, y)` resolves; if that path form fails to compile, write `x.combine(Monoid::empty())` and `Monoid::empty().combine(x)` instead. Report which.

### 3. `karpal-core/src/newtype.rs`

Replace the `Sum` newtype's doc + blanket `Semigroup` impl (currently lines 12–14 doc, 38–41 impl) with **two closed enumerations** instead of the `T: Add` blanket:

```rust
/// Newtype selecting additive [`Semigroup`] (uses `+`).
///
/// Implemented for the primitive integer types (wrapping, lawful) and
/// the primitive float types (IEEE-754, **approximately** lawful — see
/// the crate-level float caveat on [`crate::Semigroup`]). It is a closed
/// set on purpose: a blanket `T: Add` would imply every `Add` type is
/// associative, which is false.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sum<T>(pub T);

macro_rules! impl_sum_semigroup {
    ($($t:ty),*) => {
        $( impl Semigroup for Sum<$t> {
            fn combine(self, other: Self) -> Self { Sum(self.0.wrapping_add(other.0)) }
        } )*
    };
}
impl_sum_semigroup!(i8, i16, i32, i64, i128, u8, u16, u32, u64, u128);

macro_rules! impl_sum_semigroup_approx {
    ($($t:ty),*) => {
        $( impl Semigroup for Sum<$t> {
            fn combine(self, other: Self) -> Self { Sum(self.0 + other.0) }
        } )*
    };
}
impl_sum_semigroup_approx!(f32, f64);
```

Apply the **same shape** to `Product`: replace the `T: Mul` blanket with `impl_product_semigroup!` over the integer list using `wrapping_mul`, and `impl_product_semigroup_approx!` over `f32, f64` using `*`. Doc comment mirrors `Sum`'s ("multiplicative", `*`, "IEEE-754 multiplication").

Keep the existing `impl_sum_monoid!` / `impl_product_monoid!` macros exactly as they are (they already enumerate the primitives).

Add to `mod tests`:

```rust
    #[test]
    fn sum_i32_combine_is_total_at_the_boundary() {
        assert_eq!(Sum(i32::MAX).combine(Sum(1)), Sum(i32::MIN));
    }

    #[test]
    fn product_i32_combine_is_total_at_the_boundary() {
        assert_eq!(Product(i32::MAX).combine(Product(2)), Product(i32::MAX.wrapping_mul(2)));
    }

    #[test]
    fn sum_f64_is_documented_approximate() {
        let (a, b, c) = (Sum(1e20_f64), Sum(-1e20_f64), Sum(3.0));
        assert_eq!(a.combine(b).combine(c), Sum(3.0));
        assert_eq!(a.combine(b.combine(c)), Sum(0.0));
    }
```

### 4. `karpal-core/src/selective.rs`

Fix the doc comment on the trait (currently lines 9–11). Replace it verbatim with:

```rust
/// Selective functors: `Applicative` with a `select` that can inspect
/// and branch on a condition while remaining dependent on the effect.
///
/// # Laws
///
/// With `Left = Err` (the condition/else branch) and `Right = Ok` (the
/// success value), `select` satisfies:
///
/// - **Identity:** `select(fmap(x, Ok), f) == x` — wrapping every value
///   in `Ok` means no branch is taken, so `f` is never applied.
/// - **Associativity, distributivity:** required for a lawful Selective
///   (see Mokhov et al., *Applicative selective functors*); these are
///   **not yet witnessed by property tests** — see the audit law
///   inventory for the worklist.
```

Do NOT change the implementation or the existing test (they are correct — only the doc named the wrong variant).

### 5. `karpal-core/src/lib.rs`

No new public items, so **no change expected**. If the build reports `Sum`/`Product` re-exports broke, report it — do not improvise.

## Tests (complete list — every assertion enumerated)

| Test | File | Asserts |
|---|---|---|
| `i32_associativity` | semigroup.rs | `a.combine(b).combine(c) == a.combine(b.combine(c))` for arbitrary `a,b,c: i32` — via `combine` |
| `i32_combine_is_total_at_the_boundary` | semigroup.rs | `i32::MAX.combine(1) == i32::MIN` AND `i32::MIN.combine(-1) == i32::MAX` |
| `f64_identity_holds_for_finite_values` | semigroup.rs | `0.0.combine(x) == x` AND `x.combine(0.0) == x` for finite `x` |
| `f64_associativity_is_approximate_not_exact` | semigroup.rs | counterexample `(1e20,-1e20,3)` gives `3.0` left-grouped, `0.0` right-grouped; three benign triples pass an `8·EPS·max(|l|,|r|)` tolerance |
| `i32_monoid_identity_through_combine` | monoid.rs | for `x ∈ {0,1,-1,MAX,MIN,42}`: `x ∘ empty == x` AND `empty ∘ x == x` |
| `sum_i32_combine_is_total_at_the_boundary` | newtype.rs | `Sum(MAX)∘Sum(1) == Sum(MIN)` |
| `product_i32_combine_is_total_at_the_boundary` | newtype.rs | `Product(MAX)∘Product(2) == Product(MAX.wrapping_mul(2))` |
| `sum_f64_is_documented_approximate` | newtype.rs | the `Sum` counterexample: `3.0` vs `0.0` |

**Red-before-green:** before editing the impls, add `i32_combine_is_total_at_the_boundary` and `sum_i32_combine_is_total_at_the_boundary` FIRST and run them — they MUST fail (panic) against the current `+` implementation. Report the failure output, then fix the impls and make them pass. This ordering is part of the contract.

## Constraints

- No new dependencies. `proptest` is already a dev-dep; use the existing `proptest!` macro import pattern in each file.
- `no_std` gate: `karpal-core` builds with `--no-default-features`; `wrapping_add`/`wrapping_mul` are `core` methods — fine. Do not introduce `std::` paths outside `#[cfg(test)]`.
- License headers untouched.
- Do NOT run `cargo fmt` on the whole workspace; run `cargo fmt -p karpal-core` only if needed, and report it.
- Do NOT run any `git` commands.

## Completion (run and report output, filtered)

```bash
cargo test -p karpal-core 2>&1 | grep -E 'test result|FAILED|panicked' | tail -12
cargo test -p karpal-core --no-default-features 2>&1 | grep -E '^error' | wc -l
cargo build -p karpal-core --no-default-features 2>&1 | tail -2
cargo clippy -p karpal-core --all-features -- -D warnings 2>&1 | tail -3
cargo doc -p karpal-core --no-deps 2>&1 | grep -E 'warning.*(unresolved|semigroup|newtype|selective|monoid)' | head -5
```

Expected: all tests pass; `--no-default-features` test error count is **unchanged from before your edits** (the audit found 188 pre-existing errors there — F6, a separate unit; do not try to fix them); clippy clean; zero new doc warnings.

## Out of scope (explicit fences)

- F4 (full per-instance law-test matrix), F5 (law documentation for Functor/Traversable/Adjunction), F6 (no_std test configs), F7 (`//! ## Features`, 79 missing-doc warnings), F8 (all-targets clippy), F9 (bundle constructors — Phase 17-C1), F10 (Foldable).
- `Min`/`Max`/`First`/`Last` instances — audit found them lawful.
- `karpal-algebra`'s `Group`/`Module` — separate crate.
